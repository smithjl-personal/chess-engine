//! Which squares each piece attacks.
//!
//! Pawns, knights and kings have a small table that is built at compile time. For sliding pieces it
//! depends on what is in the way, so they use magic bitboards. See
//! <https://www.chessprogramming.org/Magic_Bitboards>.

use super::magics::{BISHOP_MAGICS, ROOK_MAGICS};
use crate::bitboard::Bitboard;
use crate::types::{Color, Square};
use std::sync::LazyLock;

/// A direction, as a change in row and file. Rows go down the board, like the square indices.
type Step = (i32, i32);

const WHITE_PAWN_STEPS: [Step; 2] = [(-1, -1), (-1, 1)];
const BLACK_PAWN_STEPS: [Step; 2] = [(1, -1), (1, 1)];
const BISHOP_STEPS: [Step; 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const ROOK_STEPS: [Step; 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
#[rustfmt::skip]
const KNIGHT_STEPS: [Step; 8] = [
    (-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1),
];
#[rustfmt::skip]
const KING_STEPS: [Step; 8] = [
    (-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1),
];

static PAWN_ATTACKS: [[Bitboard; 64]; 2] =
    [step_table(&WHITE_PAWN_STEPS), step_table(&BLACK_PAWN_STEPS)];
static KNIGHT_ATTACKS: [Bitboard; 64] = step_table(&KNIGHT_STEPS);
static KING_ATTACKS: [Bitboard; 64] = step_table(&KING_STEPS);
static SLIDERS: LazyLock<SliderTables> = LazyLock::new(SliderTables::new);

/// The squares that a pawn of this color could capture on.
pub fn pawn(color: Color, square: Square) -> Bitboard {
    PAWN_ATTACKS[color.index()][square.index()]
}

pub fn knight(square: Square) -> Bitboard {
    KNIGHT_ATTACKS[square.index()]
}

pub fn king(square: Square) -> Bitboard {
    KING_ATTACKS[square.index()]
}

/// Includes the first piece in each direction, no matter its color.
pub fn bishop(square: Square, occupied: Bitboard) -> Bitboard {
    let sliders = &*SLIDERS;
    sliders.table[sliders.bishop[square.index()].index(occupied)]
}

/// Includes the first piece in each direction, no matter its color.
pub fn rook(square: Square, occupied: Bitboard) -> Bitboard {
    let sliders = &*SLIDERS;
    sliders.table[sliders.rook[square.index()].index(occupied)]
}

pub fn queen(square: Square, occupied: Bitboard) -> Bitboard {
    bishop(square, occupied) | rook(square, occupied)
}

const fn is_on_board(row: i32, file: i32) -> bool {
    row >= 0 && row < 8 && file >= 0 && file < 8
}

// For loops are not available at compile time, hence the while loops.
const fn step_table(steps: &[Step]) -> [Bitboard; 64] {
    let mut table = [Bitboard::EMPTY; 64];
    let mut square = 0;
    while square < 64 {
        let mut i = 0;
        while i < steps.len() {
            let row = square / 8 + steps[i].0;
            let file = square % 8 + steps[i].1;
            if is_on_board(row, file) {
                table[square as usize].0 |= 1 << (row * 8 + file);
            }
            i += 1;
        }
        square += 1;
    }
    table
}

/// Walks in each direction until something is in the way. Slow, so only used to build the tables.
pub fn slide(square: Square, occupied: Bitboard, steps: &[Step; 4]) -> Bitboard {
    let mut attacks = Bitboard::EMPTY;
    for (row_step, file_step) in steps {
        let mut row = square.index() as i32 / 8 + row_step;
        let mut file = square.index() as i32 % 8 + file_step;
        while is_on_board(row, file) {
            let target = Square::new((row * 8 + file) as usize);
            attacks |= target.into();
            if occupied.contains(target) {
                break;
            }
            row += row_step;
            file += file_step;
        }
    }
    attacks
}

/// The squares where a piece can block the slider. The last square in each direction is left out,
/// because there is nothing behind it to block.
pub fn blocker_mask(square: Square, steps: &[Step; 4]) -> Bitboard {
    let mut mask = Bitboard::EMPTY;
    for step in steps {
        let ray = slide(square, Bitboard::EMPTY, &[*step; 4]);
        mask |= ray.fold(Bitboard::EMPTY, |inner, target| {
            let row = target.index() as i32 / 8 + step.0;
            let file = target.index() as i32 % 8 + step.1;
            if is_on_board(row, file) {
                inner | target.into()
            } else {
                inner
            }
        });
    }
    mask
}

/// All combinations of blockers within a mask.
pub fn subsets(mask: Bitboard) -> impl Iterator<Item = Bitboard> {
    let mut next = Some(0u64);
    std::iter::from_fn(move || {
        let current = next?;
        // Subtracting the mask carries through the bits outside of it, which counts up within it.
        let following = current.wrapping_sub(mask.0) & mask.0;
        next = (following != 0).then_some(following);
        Some(Bitboard(current))
    })
}

struct Magic {
    mask: Bitboard,
    magic: u64,
    shift: u32,
    offset: usize,
}

impl Magic {
    fn index(&self, occupied: Bitboard) -> usize {
        let blockers = (occupied & self.mask).0;
        self.offset + (blockers.wrapping_mul(self.magic) >> self.shift) as usize
    }
}

struct SliderTables {
    bishop: [Magic; 64],
    rook: [Magic; 64],
    table: Vec<Bitboard>,
}

impl SliderTables {
    fn new() -> Self {
        let mut table = Vec::new();
        let bishop = Self::add_piece(&mut table, &BISHOP_MAGICS, &BISHOP_STEPS);
        let rook = Self::add_piece(&mut table, &ROOK_MAGICS, &ROOK_STEPS);
        SliderTables {
            bishop,
            rook,
            table,
        }
    }

    fn add_piece(table: &mut Vec<Bitboard>, magics: &[u64; 64], steps: &[Step; 4]) -> [Magic; 64] {
        std::array::from_fn(|index| {
            let square = Square::new(index);
            let mask = blocker_mask(square, steps);
            let magic = Magic {
                mask,
                magic: magics[index],
                shift: 64 - mask.count(),
                offset: table.len(),
            };

            table.resize(table.len() + (1 << mask.count()), Bitboard::EMPTY);
            for blockers in subsets(mask) {
                table[magic.index(blockers)] = slide(square, blockers, steps);
            }
            magic
        })
    }
}

/// The directions of the sliding pieces, for the magic number generator.
pub const fn bishop_steps() -> &'static [Step; 4] {
    &BISHOP_STEPS
}

pub const fn rook_steps() -> &'static [Step; 4] {
    &ROOK_STEPS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_tables_match_the_slow_version() {
        for index in 0..64 {
            let square = Square::new(index);
            for blockers in subsets(blocker_mask(square, &BISHOP_STEPS)) {
                let expected = slide(square, blockers, &BISHOP_STEPS);
                assert_eq!(bishop(square, blockers), expected);
            }
            for blockers in subsets(blocker_mask(square, &ROOK_STEPS)) {
                assert_eq!(rook(square, blockers), slide(square, blockers, &ROOK_STEPS));
            }
        }
    }

    #[test]
    fn attacks_do_not_wrap_around_the_board() {
        assert_eq!(knight(Square::A1).count(), 2);
        assert_eq!(king(Square::H1).count(), 3);
        assert_eq!(pawn(Color::White, "h2".parse().unwrap()).count(), 1);
        assert_eq!(pawn(Color::White, "a8".parse().unwrap()).count(), 0);
        assert_eq!(rook(Square::A1, Bitboard::EMPTY).count(), 14);
    }
}
