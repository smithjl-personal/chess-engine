//! The parts of the Lichess messages that we use. See <https://lichess.org/api#tag/Bot>.

use crate::search::Clock;
use crate::types::Color;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
}

/// Messages about the account.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AccountEvent {
    Challenge {
        challenge: Challenge,
    },
    GameStart {
        game: GameId,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub struct Challenge {
    pub id: String,
    pub challenger: Option<Player>,
    pub variant: Variant,
}

#[derive(Debug, Deserialize)]
pub struct Variant {
    pub key: String,
}

#[derive(Debug, Deserialize)]
pub struct GameId {
    pub id: String,
}

/// Messages about a single game.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameEvent {
    /// Always the first message.
    GameFull(GameFull),
    GameState(GameState),
    ChatLine(ChatLine),
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFull {
    pub white: Player,
    pub black: Player,
    /// Either a FEN or `startpos`.
    pub initial_fen: String,
    pub state: GameState,
}

#[derive(Debug, Deserialize)]
pub struct Player {
    /// The username in lowercase. Not there for the built-in computer players.
    pub id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GameState {
    /// All moves since the start of the game, separated by spaces.
    pub moves: String,
    pub status: String,
    // What is left on the clocks, in milliseconds.
    wtime: u64,
    btime: u64,
    winc: u64,
    binc: u64,
}

impl GameState {
    pub fn is_ongoing(&self) -> bool {
        matches!(self.status.as_str(), "created" | "started")
    }

    pub fn clock(&self, color: Color) -> Clock {
        let (remaining, increment) = match color {
            Color::White => (self.wtime, self.winc),
            Color::Black => (self.btime, self.binc),
        };
        Clock {
            remaining: Duration::from_millis(remaining),
            increment: Duration::from_millis(increment),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ChatLine {
    pub username: String,
    pub text: String,
    pub room: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_messages_and_fields_are_fine() {
        let event = serde_json::from_str(r#"{"type":"opponentGone","gone":true}"#).unwrap();
        assert!(matches!(event, GameEvent::Other));

        let event = r#"{"type":"gameState","moves":"e2e4","wtime":1,"btime":2,"winc":3,"binc":4,
            "status":"started","bdraw":true}"#;
        let GameEvent::GameState(state) = serde_json::from_str(event).unwrap() else {
            panic!("Expected a game state.");
        };
        assert!(state.is_ongoing());
        let clock = state.clock(Color::Black);
        assert_eq!(clock.remaining, Duration::from_millis(2));
        assert_eq!(clock.increment, Duration::from_millis(4));
    }

    #[test]
    fn computer_players_have_no_id() {
        let player: Player = serde_json::from_str(r#"{"aiLevel":3}"#).unwrap();
        assert_eq!(player.id, None);
    }
}
