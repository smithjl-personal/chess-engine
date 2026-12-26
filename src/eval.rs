//! Judging a position without looking ahead. All values are in centipawns.

use crate::board::Position;
use crate::types::{Color, PieceType, Square};

/// How good the position is for the side to move.
pub fn evaluate(position: &Position) -> i32 {
    let us = position.side_to_move();
    let phase = game_phase(position);
    side_score(position, us, phase) - side_score(position, !us, phase)
}

const FULL_PHASE: i32 = 24;

/// How many pieces are left, from [`FULL_PHASE`] at the start to 0 with only kings and pawns.
fn game_phase(position: &Position) -> i32 {
    let count = |piece_type| position.by_type(piece_type).count() as i32;
    let phase = count(PieceType::Knight)
        + count(PieceType::Bishop)
        + count(PieceType::Rook) * 2
        + count(PieceType::Queen) * 4;
    // Promotions could bring it above the maximum.
    phase.min(FULL_PHASE)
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

fn side_score(position: &Position, color: Color, phase: i32) -> i32 {
    let mut score = king_score(position, color, phase);
    for (piece_type, table) in [
        (PieceType::Pawn, &PAWN_SQUARES),
        (PieceType::Knight, &KNIGHT_SQUARES),
        (PieceType::Bishop, &BISHOP_SQUARES),
        (PieceType::Rook, &ROOK_SQUARES),
        (PieceType::Queen, &QUEEN_SQUARES),
    ] {
        for square in position.pieces(color, piece_type) {
            score += piece_value(piece_type) + square_value(table, color, square);
        }
    }
    score
}

/// The king has to hide while there are many pieces, but becomes useful when they are gone. So
/// this gradually moves from one table to the other.
fn king_score(position: &Position, color: Color, phase: i32) -> i32 {
    let king = position.king_square(color);
    let middlegame = square_value(&KING_SQUARES, color, king);
    let endgame = square_value(&KING_ENDGAME_SQUARES, color, king);
    let mut score = (middlegame * phase + endgame * (FULL_PHASE - phase)) / FULL_PHASE;

    // The king has to help to mate a lone king.
    let is_opponent_alone = position.by_color(!color).count() == 1;
    if is_opponent_alone {
        score += 10 * (7 - king.distance(position.king_square(!color)) as i32);
    }
    score
}

fn square_value(table: &SquareTable, color: Color, square: Square) -> i32 {
    match color {
        Color::White => table[square.index()],
        Color::Black => table[square.flip().index()],
    }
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

#[rustfmt::skip]
const KING_ENDGAME_SQUARES: SquareTable = [
    -50, -35, -25, -20, -20, -25, -35, -50,
    -35, -15,  -5,   0,   0,  -5, -15, -35,
    -25,  -5,  15,  20,  20,  15,  -5, -25,
    -20,   0,  20,  30,  30,  20,   0, -20,
    -20,   0,  20,  30,  30,  20,   0, -20,
    -25,  -5,  15,  20,  20,  15,  -5, -25,
    -35, -15,  -5,   0,   0,  -5, -15, -35,
    -50, -35, -25, -20, -20, -25, -35, -50,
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

    #[test]
    fn king_belongs_in_the_center_only_in_the_endgame() {
        let score = |fen: &str| evaluate(&fen.parse().unwrap());
        let center = score("4k3/pppp4/8/8/4K3/8/PPPP4/8 w - - 0 1");
        let corner = score("4k3/pppp4/8/8/8/8/PPPP4/6K1 w - - 0 1");
        assert!(center > corner);

        let center = score("rnbqkbnr/pppp4/8/8/4K3/8/PPPP4/RNBQ1BNR w kq - 0 1");
        let home = score("rnbqkbnr/pppp4/8/8/8/8/PPPP4/RNBQKBNR w kq - 0 1");
        assert!(center < home);
    }
}
