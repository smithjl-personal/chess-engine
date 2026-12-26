//! Judging a position without looking ahead. All values are in centipawns.

use crate::board::Position;
use crate::types::{Color, PieceType, Square};

/// How good the position is for the side to move.
pub fn evaluate(position: &Position) -> i32 {
    let us = position.side_to_move();
    side_score(position, us) - side_score(position, !us)
}

pub const fn piece_value(piece_type: PieceType) -> i32 {
    match piece_type {
        PieceType::Pawn => 100,
        PieceType::Knight => 300,
        PieceType::Bishop => 320,
        PieceType::Rook => 500,
        PieceType::Queen => 900,
        PieceType::King => 0,
    }
}

fn side_score(position: &Position, color: Color) -> i32 {
    let mut score = 0;
    for piece_type in PieceType::ALL {
        for square in position.pieces(color, piece_type) {
            score += piece_value(piece_type) + square_value(piece_type, color, square);
        }
    }
    score
}

fn square_value(piece_type: PieceType, color: Color, square: Square) -> i32 {
    let square = match color {
        Color::White => square,
        Color::Black => square.flip(),
    };
    let table = match piece_type {
        PieceType::Pawn => &PAWN_SQUARES,
        PieceType::Knight => &KNIGHT_SQUARES,
        PieceType::Bishop => &BISHOP_SQUARES,
        PieceType::Rook => &ROOK_SQUARES,
        PieceType::Queen => &QUEEN_SQUARES,
        PieceType::King => &KING_SQUARES,
    };
    table[square.index()]
}

// Bonuses for having a piece on a square, from white's point of view.
type SquareTable = [i32; 64];

#[rustfmt::skip]
const PAWN_SQUARES: SquareTable = [
      0,   0,   0,   0,   0,   0,   0,   0,
    100, 100, 100, 100, 100, 100, 100, 100,
     40,  40,  40,  40,  40,  40,  40,  40,
     20,  20,  20,  20,  20,  20,  20,  20,
     10,  10,  10,  10,  10,  10,  10,  10,
      5,   5,   5,   5,   5,   5,   5,   5,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const KNIGHT_SQUARES: SquareTable = [
    -30, -20, -20, -20, -20, -20, -20, -30,
    -20, -10,   0,   0,   0,   0, -10, -20,
    -20,   0,  25,  25,  25,  25,   0, -20,
    -20,   0,  25,  30,  30,  25,   0, -20,
    -20,   0,  25,  30,  30,  25,   0, -20,
    -20,   0,  25,  25,  25,  25,   0, -20,
    -20, -10,   0,   0,   0,   0, -10, -20,
    -30, -20, -20, -20, -20, -20, -20, -30,
];

#[rustfmt::skip]
const BISHOP_SQUARES: SquareTable = [
     -5,   0,   0,   0,   0,   0,   0,  -5,
      0,   5,   5,   5,   5,   5,   5,   0,
      0,   5,  25,  25,  25,  25,   5,   0,
      0,   5,  25,  30,  30,  25,   5,   0,
      0,   5,  25,  30,  30,  25,   5,   0,
      0,   5,  25,  25,  25,  25,   5,   0,
      0,   5,   5,   5,   5,   5,   5,   0,
     -5,   0,   0,   0,   0,   0,   0,  -5,
];

#[rustfmt::skip]
const ROOK_SQUARES: SquareTable = [
      0,   0,   0,   0,   0,   0,   0,   0,
      5,   5,   5,   5,   5,   5,   5,   5,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
      5,   5,   5,   5,   5,   5,   5,   5,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const QUEEN_SQUARES: SquareTable = [
     -5,   0,   0,   0,   0,   0,   0,  -5,
      0,   0,   0,   0,   0,   0,   0,   0,
      0,   0,  25,  25,  25,  25,   0,   0,
      0,   0,  25,  30,  30,  25,   0,   0,
      0,   0,  25,  30,  30,  25,   0,   0,
      0,   0,  25,  25,  25,  25,   0,   0,
      0,   0,   0,   0,   0,   0,   0,   0,
     -5,   0,   0,   0,   0,   0,   0,  -5,
];

#[rustfmt::skip]
const KING_SQUARES: SquareTable = [
     30,  30,  25, -10, -10, -10,  30,  30,
    -20, -10, -10, -10, -10, -10, -10, -20,
    -30, -30, -30, -30, -30, -30, -30, -30,
    -30, -30, -30, -30, -30, -30, -30, -30,
    -30, -30, -30, -30, -30, -30, -30, -30,
    -30, -30, -30, -30, -30, -30, -30, -30,
    -20, -10, -10, -10, -10, -10, -10, -20,
     30,  30,  25, -10, -10, -10,  30,  30,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_are_judged_equally() {
        let white: Position = "4k3/8/8/3p4/8/8/PP6/RNB1K3 w Q - 0 1".parse().unwrap();
        let black: Position = "rnb1k3/pp6/8/8/3P4/8/8/4K3 b q - 0 1".parse().unwrap();
        assert_eq!(evaluate(&white), evaluate(&black));
        assert!(evaluate(&white) > 0);
    }
}
