use crate::types::{Color, Square};
use std::fmt;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CastleSide {
    Short,
    Long,
}

/// The squares involved in castling.
pub struct CastleSquares {
    pub king_from: Square,
    pub rook_from: Square,
    /// Also the square the king passes over, so it may not be attacked.
    pub rook_to: Square,
}

impl CastleSquares {
    pub const fn new(color: Color, side: CastleSide) -> Self {
        let (king_from, rook_from, rook_to) = match (color, side) {
            (Color::White, CastleSide::Short) => (Square::E1, Square::H1, Square::F1),
            (Color::White, CastleSide::Long) => (Square::E1, Square::A1, Square::D1),
            (Color::Black, CastleSide::Short) => (Square::E8, Square::H8, Square::F8),
            (Color::Black, CastleSide::Long) => (Square::E8, Square::A8, Square::D8),
        };
        CastleSquares {
            king_from,
            rook_from,
            rook_to,
        }
    }
}

/// Which castling moves are still available, as a set of 4 bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CastlingRights(u8);

impl CastlingRights {
    pub const NONE: CastlingRights = CastlingRights(0);

    /// The FEN letter of each right, in bit order.
    const LETTERS: [(char, Color, CastleSide); 4] = [
        ('K', Color::White, CastleSide::Short),
        ('Q', Color::White, CastleSide::Long),
        ('k', Color::Black, CastleSide::Short),
        ('q', Color::Black, CastleSide::Long),
    ];

    const fn bit(color: Color, side: CastleSide) -> u8 {
        1 << (color as u8 * 2 + side as u8)
    }

    pub const fn has(self, color: Color, side: CastleSide) -> bool {
        self.0 & Self::bit(color, side) != 0
    }

    pub fn add(&mut self, color: Color, side: CastleSide) {
        self.0 |= Self::bit(color, side);
    }

    /// Updates the rights after a move. Any move from or to a king's or rook's starting square
    /// means that the piece moved or got captured.
    pub fn update(&mut self, from: Square, to: Square) {
        self.0 &= KEPT_RIGHTS[from.index()] & KEPT_RIGHTS[to.index()];
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub fn from_letter(letter: char) -> Option<(Color, CastleSide)> {
        Self::LETTERS
            .into_iter()
            .find(|(l, _, _)| *l == letter)
            .map(|(_, color, side)| (color, side))
    }
}

/// The FEN notation, like `KQkq` or `-`.
impl fmt::Display for CastlingRights {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if *self == Self::NONE {
            return write!(f, "-");
        }
        for (letter, color, side) in Self::LETTERS {
            if self.has(color, side) {
                write!(f, "{letter}")?;
            }
        }
        Ok(())
    }
}

/// The rights that remain after a move touches a square.
static KEPT_RIGHTS: [u8; 64] = {
    let mut kept = [0b1111; 64];
    kept[Square::E1.index()] = 0b1100;
    kept[Square::H1.index()] = 0b1110;
    kept[Square::A1.index()] = 0b1101;
    kept[Square::E8.index()] = 0b0011;
    kept[Square::H8.index()] = 0b1011;
    kept[Square::A8.index()] = 0b0111;
    kept
};
