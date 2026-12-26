//! Finding the moves in a position.
//!
//! This first generates pseudo-legal moves, which may leave the king in check. The search checks
//! them with [`is_legal`] right before playing them, since it often does not need all of them.

pub mod attacks;
mod magics;

use crate::bitboard::Bitboard;
use crate::board::{CastleSide, CastleSquares, Position};
use crate::moves::{Move, MoveKind, MoveList};
use crate::types::{Color, PieceType, Square};

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum MoveFilter {
    All,
    /// Only captures and queen promotions, the moves that change the material.
    Tactical,
}

pub fn legal_moves(position: &Position) -> MoveList {
    let mut moves = pseudo_legal_moves(position, MoveFilter::All);
    moves.retain(|m| is_legal(position, m));
    moves
}

pub fn has_legal_move(position: &Position) -> bool {
    pseudo_legal_moves(position, MoveFilter::All)
        .iter()
        .any(|m| is_legal(position, *m))
}

/// Finds the legal move that matches UCI notation, like `e2e4` or `e7e8q`.
pub fn parse_move(position: &Position, text: &str) -> Option<Move> {
    legal_moves(position).iter().copied().find(|m| {
        // Some programs write castling as the king capturing its own rook.
        let is_king_takes_rook = m.is_castle() && {
            let side = match m.kind() {
                MoveKind::CastleShort => CastleSide::Short,
                _ => CastleSide::Long,
            };
            let squares = CastleSquares::new(position.side_to_move(), side);
            text == format!("{}{}", squares.king_from, squares.rook_from)
        };
        m.to_string() == text || is_king_takes_rook
    })
}

/// Whether a pseudo-legal move keeps our own king safe.
pub fn is_legal(position: &Position, m: Move) -> bool {
    let us = position.side_to_move();
    let king = position.king_square(us);
    let (from, to) = (Bitboard::from(m.from()), Bitboard::from(m.to()));

    let mut captured = to;
    if m.kind() == MoveKind::EnPassant {
        captured = to_bitboard(m.to().forward(!us));
    }

    // Look at the board as it would be after the move.
    let occupied = (position.occupied() & !from & !captured) | to;
    let king_after = if m.from() == king { m.to() } else { king };
    (position.attackers(king_after, !us, occupied) & !captured).is_empty()
}

fn to_bitboard(square: Option<Square>) -> Bitboard {
    square.map_or(Bitboard::EMPTY, Bitboard::from)
}

pub fn pseudo_legal_moves(position: &Position, filter: MoveFilter) -> MoveList {
    let mut moves = MoveList::new();
    let us = position.side_to_move();
    let occupied = position.occupied();

    add_pawn_moves(position, filter, &mut moves);
    for piece_type in [
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ] {
        for from in position.pieces(us, piece_type) {
            let targets = match piece_type {
                PieceType::Knight => attacks::knight(from),
                PieceType::Bishop => attacks::bishop(from, occupied),
                PieceType::Rook => attacks::rook(from, occupied),
                PieceType::Queen => attacks::queen(from, occupied),
                PieceType::King => attacks::king(from),
                PieceType::Pawn => unreachable!("Pawns are handled separately."),
            };
            for to in targets & position.by_color(!us) {
                moves.push(Move::new(from, to, MoveKind::Capture));
            }
            if filter == MoveFilter::All {
                for to in targets & !occupied {
                    moves.push(Move::new(from, to, MoveKind::Quiet));
                }
            }
        }
    }
    if filter == MoveFilter::All {
        add_castling_moves(position, &mut moves);
    }
    moves
}

fn add_pawn_moves(position: &Position, filter: MoveFilter, moves: &mut MoveList) {
    let us = position.side_to_move();
    let occupied = position.occupied();
    let (start_rank, last_rank) = match us {
        Color::White => (1, 7),
        Color::Black => (6, 0),
    };

    for from in position.pieces(us, PieceType::Pawn) {
        for to in attacks::pawn(us, from) & position.by_color(!us) {
            if to.rank() == last_rank {
                moves.push(Move::new(from, to, MoveKind::CapturePromoteQueen));
                if filter == MoveFilter::All {
                    moves.push(Move::new(from, to, MoveKind::CapturePromoteKnight));
                    moves.push(Move::new(from, to, MoveKind::CapturePromoteRook));
                    moves.push(Move::new(from, to, MoveKind::CapturePromoteBishop));
                }
            } else {
                moves.push(Move::new(from, to, MoveKind::Capture));
            }
        }

        if let Some(to) = position.en_passant() {
            if attacks::pawn(us, from).contains(to) {
                moves.push(Move::new(from, to, MoveKind::EnPassant));
            }
        }

        let one_step = from.forward(us).expect("Pawns are never on the last rank.");
        if occupied.contains(one_step) {
            continue;
        }
        if one_step.rank() == last_rank {
            moves.push(Move::new(from, one_step, MoveKind::PromoteQueen));
            if filter == MoveFilter::All {
                moves.push(Move::new(from, one_step, MoveKind::PromoteKnight));
                moves.push(Move::new(from, one_step, MoveKind::PromoteRook));
                moves.push(Move::new(from, one_step, MoveKind::PromoteBishop));
            }
        } else if filter == MoveFilter::All {
            moves.push(Move::new(from, one_step, MoveKind::Quiet));
            if from.rank() == start_rank {
                let two_steps = one_step.forward(us).expect("Still on the board.");
                if !occupied.contains(two_steps) {
                    moves.push(Move::new(from, two_steps, MoveKind::DoublePush));
                }
            }
        }
    }
}

fn add_castling_moves(position: &Position, moves: &mut MoveList) {
    let us = position.side_to_move();
    let occupied = position.occupied();
    for (side, kind) in [
        (CastleSide::Short, MoveKind::CastleShort),
        (CastleSide::Long, MoveKind::CastleLong),
    ] {
        if !position.castling().has(us, side) {
            continue;
        }

        let squares = CastleSquares::new(us, side);
        // A rook on the king's square sees the other rook only when there is nothing in between.
        let is_path_clear = attacks::rook(squares.king_from, occupied).contains(squares.rook_from);
        // Whether the destination is attacked, is checked for every king move.
        let is_path_safe = [squares.king_from, squares.rook_to]
            .into_iter()
            .all(|square| position.attackers(square, !us, occupied).is_empty());
        if is_path_clear && is_path_safe {
            let king_to = match side {
                CastleSide::Short => squares.king_from.index() + 2,
                CastleSide::Long => squares.king_from.index() - 2,
            };
            moves.push(Move::new(squares.king_from, Square::new(king_to), kind));
        }
    }
}

/// Counts the positions that can be reached in `depth` moves. The results are known for many
/// positions, so this is a great way to test the move generator.
pub fn perft(position: &mut Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let moves = legal_moves(position);
    if depth == 1 {
        return moves.len() as u64;
    }

    moves
        .iter()
        .map(|m| {
            let undo = position.make_move(*m);
            let count = perft(position, depth - 1);
            position.unmake_move(*m, undo);
            count
        })
        .sum()
}
