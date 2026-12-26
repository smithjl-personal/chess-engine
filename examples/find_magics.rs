//! Searches for new magic numbers, and prints them in the format of `src/movegen/magics.rs`.

use chess_engine::bitboard::Bitboard;
use chess_engine::movegen::attacks::{bishop_steps, blocker_mask, rook_steps, slide, subsets};
use chess_engine::types::Square;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Numbers with few bits set are much more likely to work.
    fn next_sparse(&mut self) -> u64 {
        self.next() & self.next() & self.next()
    }
}

/// Tries random numbers, until one gives a different index to blockers with different attacks.
fn find_magic(random: &mut Random, square: Square, steps: &[(i32, i32); 4]) -> u64 {
    let mask = blocker_mask(square, steps);
    let shift = 64 - mask.count();
    let entries: Vec<(Bitboard, Bitboard)> = subsets(mask)
        .map(|blockers| (blockers, slide(square, blockers, steps)))
        .collect();

    loop {
        let magic = random.next_sparse();
        let mut table = vec![None; entries.len()];
        let is_valid = entries.iter().all(|(blockers, attacks)| {
            let index = (blockers.0.wrapping_mul(magic) >> shift) as usize;
            *table[index].get_or_insert(*attacks) == *attacks
        });
        if is_valid {
            return magic;
        }
    }
}

fn main() {
    let mut random = Random(0x2545f4914f6cdd1d);
    for (name, steps) in [("ROOK", rook_steps()), ("BISHOP", bishop_steps())] {
        println!("#[rustfmt::skip]\npub const {name}_MAGICS: [u64; 64] = [");
        for row in 0..16 {
            let magics: Vec<String> = (0..4)
                .map(|i| find_magic(&mut random, Square::new(row * 4 + i), steps))
                .map(|magic| format!("0x{magic:016x}"))
                .collect();
            println!("    {},", magics.join(", "));
        }
        println!("];\n");
    }
}
