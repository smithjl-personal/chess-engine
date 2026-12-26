//! A game in progress: the position, and what is needed to recognize a draw by repetition.

use crate::board::{FenError, Position};
use crate::movegen;
use crate::moves::Move;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Checkmate,
    Stalemate,
    Repetition,
    FiftyMoveRule,
    InsufficientMaterial,
}

#[derive(Clone, Debug, Default)]
pub struct Game {
    position: Position,
    /// The hashes of all earlier positions, oldest first.
    history: Vec<u64>,
}

impl Game {
    pub fn from_fen(fen: &str) -> Result<Self, FenError> {
        Ok(Game {
            position: fen.parse()?,
            history: Vec::new(),
        })
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn history(&self) -> &[u64] {
        &self.history
    }

    /// Plays a legal move.
    pub fn play(&mut self, m: Move) {
        self.history.push(self.position.hash());
        self.position.make_move(m);
    }

    /// Plays a move in UCI notation. Returns false if it is not legal.
    pub fn play_text(&mut self, text: &str) -> bool {
        match movegen::parse_move(&self.position, text) {
            Some(m) => {
                self.play(m);
                true
            }
            None => false,
        }
    }

    /// How the game ended, or `None` if it is still going.
    pub fn outcome(&self) -> Option<Outcome> {
        if !movegen::has_legal_move(&self.position) {
            return Some(if self.position.is_in_check() {
                Outcome::Checkmate
            } else {
                Outcome::Stalemate
            });
        }

        let hash = self.position.hash();
        if self.history.iter().filter(|h| **h == hash).count() >= 2 {
            Some(Outcome::Repetition)
        } else if self.position.halfmove_clock() >= 100 {
            Some(Outcome::FiftyMoveRule)
        } else if self.position.is_insufficient_material() {
            Some(Outcome::InsufficientMaterial)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(fen: &str, moves: &str) -> Game {
        let mut game = Game::from_fen(fen).unwrap();
        for m in moves.split_whitespace() {
            assert!(game.play_text(m), "{m} should be legal.");
        }
        game
    }

    #[test]
    fn recognizes_how_games_end() {
        use crate::board::START_FEN;
        let shuffle = "g1f3 g8f6 f3g1 f6g8";
        let twice = format!("{shuffle} {shuffle}");
        for (fen, moves, outcome) in [
            (START_FEN, "", None),
            (START_FEN, "f2f3 e7e5 g2g4 d8h4", Some(Outcome::Checkmate)),
            (
                "7k/8/5K2/8/8/8/8/6Q1 w - - 0 1",
                "g1g6",
                Some(Outcome::Stalemate),
            ),
            (START_FEN, shuffle, None),
            (START_FEN, &twice, Some(Outcome::Repetition)),
            (
                "4k3/8/8/8/8/8/8/R3K3 w - - 99 80",
                "a1a2",
                Some(Outcome::FiftyMoveRule),
            ),
            (
                "4k3/8/8/8/8/8/3p4/3NK3 w - - 0 1",
                "e1d2",
                Some(Outcome::InsufficientMaterial),
            ),
        ] {
            assert_eq!(play(fen, moves).outcome(), outcome, "{fen} {moves}");
        }
    }

    #[test]
    fn illegal_moves_are_rejected() {
        let mut game = Game::default();
        for text in ["e2e5", "e7e5", "", "e2", "e2e4q", "a\u{e9}b4", "hello"] {
            assert!(!game.play_text(text), "Played `{text}`.");
        }
        assert_eq!(game.position(), &Position::default());
    }

    #[test]
    fn castling_can_be_written_as_king_takes_rook() {
        let game = play("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1h1");
        assert_eq!(game.position().to_fen(), "4k3/8/8/8/8/8/8/R4RK1 b - - 1 1");
    }
}
