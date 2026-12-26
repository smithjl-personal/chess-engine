//! Zobrist hashing: every feature of a position has a random number, and the hash of a position is
//! all of them XORed together. This makes it cheap to update after a move.

use super::CastlingRights;
use crate::types::{Piece, Square};

struct Keys {
    pieces: [[[u64; 64]; 6]; 2],
    castling: [u64; 16],
    en_passant_file: [u64; 8],
    black_to_move: u64,
}

/// SplitMix64, a small random number generator that can run at compile time.
const fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

const fn generate_keys() -> Keys {
    // A fixed seed, so that bugs are reproducible.
    let mut state = 2;
    let mut keys = Keys {
        pieces: [[[0; 64]; 6]; 2],
        castling: [0; 16],
        en_passant_file: [0; 8],
        black_to_move: next_random(&mut state),
    };

    // For loops are not available at compile time.
    let mut i = 0;
    while i < 2 * 6 * 64 {
        keys.pieces[i / (6 * 64)][i / 64 % 6][i % 64] = next_random(&mut state);
        i += 1;
    }
    i = 0;
    while i < 16 {
        keys.castling[i] = next_random(&mut state);
        i += 1;
    }
    i = 0;
    while i < 8 {
        keys.en_passant_file[i] = next_random(&mut state);
        i += 1;
    }
    keys
}

static KEYS: Keys = generate_keys();

pub fn piece(piece: Piece, square: Square) -> u64 {
    KEYS.pieces[piece.color.index()][piece.piece_type.index()][square.index()]
}

pub fn castling(rights: CastlingRights) -> u64 {
    KEYS.castling[rights.index()]
}

pub fn en_passant(square: Square) -> u64 {
    KEYS.en_passant_file[square.file()]
}

pub fn black_to_move() -> u64 {
    KEYS.black_to_move
}
