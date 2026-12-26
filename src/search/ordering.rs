//! Deciding which moves to look at first. Alpha-beta can skip most of the work, but only when a
//! good move is found early.

use super::score::MAX_PLY;
use crate::board::Position;
use crate::eval::piece_value;
use crate::moves::{Move, MoveKind, MoveList};
use crate::types::PieceType;

// The groups of moves, in the order that they are searched.
const TABLE_MOVE: i32 = 4_000_000;
const TACTICAL: i32 = 3_000_000;
const KILLER: i32 = 2_000_000;
const MAX_HISTORY: i32 = 1_000_000;

/// Remembers which quiet moves worked well in similar positions.
pub struct QuietHistory {
    /// The last two quiet moves that were too good for the opponent to allow, for each ply.
    killers: [[Option<Move>; 2]; MAX_PLY],
    /// How often a move was too good to allow, by color, origin and destination.
    scores: Box<[[[i32; 64]; 64]; 2]>,
}

impl QuietHistory {
    pub fn new() -> Self {
        QuietHistory {
            killers: [[None; 2]; MAX_PLY],
            scores: Box::new([[[0; 64]; 64]; 2]),
        }
    }

    pub fn start_new_search(&mut self) {
        self.killers = [[None; 2]; MAX_PLY];
        // Recent results matter more.
        for score in self.scores.iter_mut().flatten().flatten() {
            *score /= 4;
        }
    }

    /// Call this when a quiet move turned out to be too good for the opponent to allow.
    pub fn add_success(&mut self, position: &Position, m: Move, depth: u8, ply: usize) {
        let killers = &mut self.killers[ply];
        if killers[0] != Some(m) {
            killers[1] = killers[0];
            killers[0] = Some(m);
        }

        let color = position.side_to_move().index();
        let score = &mut self.scores[color][m.from().index()][m.to().index()];
        *score = (*score + depth as i32 * depth as i32).min(MAX_HISTORY);
    }

    fn score(&self, position: &Position, m: Move, ply: usize) -> i32 {
        if self.killers[ply].contains(&Some(m)) {
            return KILLER;
        }
        self.scores[position.side_to_move().index()][m.from().index()][m.to().index()]
    }
}

/// Goes through moves from most to least promising.
pub struct MovePicker {
    moves: MoveList,
    scores: [i32; 256],
    next: usize,
}

impl MovePicker {
    pub fn new(
        position: &Position,
        moves: MoveList,
        table_move: Option<Move>,
        history: &QuietHistory,
        ply: usize,
    ) -> Self {
        let mut scores = [0; 256];
        for (score, m) in scores.iter_mut().zip(moves.iter().copied()) {
            *score = if Some(m) == table_move {
                TABLE_MOVE
            } else if is_tactical(m) {
                TACTICAL + tactical_score(position, m)
            } else {
                history.score(position, m, ply)
            };
        }
        MovePicker {
            moves,
            scores,
            next: 0,
        }
    }
}

impl Iterator for MovePicker {
    type Item = Move;

    // Sorting everything up front would be a waste, since we often stop after a few moves.
    fn next(&mut self) -> Option<Move> {
        let current = self.next;
        let mut best = current;
        for i in current + 1..self.moves.len() {
            if self.scores[i] > self.scores[best] {
                best = i;
            }
        }
        let m = *self.moves.get(best)?;
        self.moves.swap(current, best);
        self.scores.swap(current, best);
        self.next += 1;
        Some(m)
    }
}

/// Moves that change the material.
pub fn is_tactical(m: Move) -> bool {
    m.is_capture() || m.promotion() == Some(PieceType::Queen)
}

/// Prefers capturing valuable pieces, with the least valuable piece possible.
fn tactical_score(position: &Position, m: Move) -> i32 {
    let value_at = |square| {
        position
            .piece_at(square)
            .map_or(0, |piece| piece_value(piece.piece_type))
    };
    let captured = if m.kind() == MoveKind::EnPassant {
        piece_value(PieceType::Pawn)
    } else {
        value_at(m.to())
    };
    let attacker = match position.piece_at(m.from()) {
        // The king has no value, but it is the last piece that you would want to use.
        Some(piece) if piece.piece_type == PieceType::King => 1_000,
        _ => value_at(m.from()),
    };
    let promotion = m.promotion().map_or(0, piece_value);
    (captured + promotion) * 10 - attacker / 10
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::legal_moves;

    #[test]
    fn promising_moves_come_first() {
        // The pawn and rook can capture the queen, and the rook can also capture a pawn.
        let position: Position = "4k3/8/8/3q4/2P5/8/3R4/K7 w - - 0 1".parse().unwrap();
        let find = |text: &str| crate::movegen::parse_move(&position, text).unwrap();
        let mut history = QuietHistory::new();
        history.add_success(&position, find("d2a2"), 3, 1);
        history.add_success(&position, find("a1b2"), 3, 0);

        let moves = legal_moves(&position);
        let count = moves.len();
        let picker = MovePicker::new(&position, moves, Some(find("a1b1")), &history, 0);
        let order: Vec<String> = picker.map(|m| m.to_string()).collect();
        assert_eq!(order[..5], ["a1b1", "c4d5", "d2d5", "a1b2", "d2a2"]);
        assert_eq!(order.len(), count);
    }
}
