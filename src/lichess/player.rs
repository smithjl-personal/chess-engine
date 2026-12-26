//! Playing a single game on Lichess.

use super::client::{Client, Error};
use super::events::{ChatLine, GameEvent, GameFull, GameState};
use super::Backoff;
use crate::game::Game;
use crate::search::{Limits, SearchResult, Searcher, DEFAULT_HASH_MEGABYTES};
use crate::types::Color;
use std::time::Duration;

const MOVE_ATTEMPTS: usize = 3;

pub struct Player {
    client: Client,
    bot_id: String,
    game_id: String,
    max_time: Duration,
    /// `None` while it is searching on another thread.
    searcher: Option<Searcher>,
    /// Known after the first message.
    setup: Option<Setup>,
    /// The moves that led to the last position where we made a move.
    answered: Option<String>,
}

struct Setup {
    initial_fen: String,
    our_color: Color,
}

impl Player {
    pub fn new(client: Client, bot_id: String, game_id: String, max_time: Duration) -> Self {
        Player {
            client,
            bot_id,
            game_id,
            max_time,
            searcher: None,
            setup: None,
            answered: None,
        }
    }

    /// Plays until the game is over, and reconnects when needed.
    pub async fn run(mut self) {
        let mut backoff = Backoff::default();
        loop {
            match self.play_until_disconnected(&mut backoff).await {
                Ok(true) => return,
                Ok(false) => self.log("The connection was closed."),
                Err(e) if e.is_temporary() => self.log(&format!("Lost the connection, {e}.")),
                Err(e) => return self.log(&format!("Giving up, {e}.")),
            }
            backoff.wait().await;
        }
    }

    fn log(&self, message: &str) {
        println!("[{}] {message}", self.game_id);
    }

    /// Returns true when the game is over.
    async fn play_until_disconnected(&mut self, backoff: &mut Backoff) -> Result<bool, Error> {
        let mut events = self.client.game_events(&self.game_id).await?;
        while let Some(event) = events.next().await? {
            backoff.reset();
            let state = match event {
                GameEvent::GameFull(full) => {
                    self.setup = self.read_setup(&full);
                    // Our last move may not have arrived, so answer again if it is still our turn.
                    self.answered = None;
                    full.state
                }
                GameEvent::GameState(state) => state,
                GameEvent::ChatLine(chat) => {
                    self.handle_chat(&chat).await;
                    continue;
                }
                GameEvent::Other => continue,
            };

            if !state.is_ongoing() {
                self.log(&format!("The game is over: {}.", state.status));
                return Ok(true);
            }
            self.handle_state(&state).await?;
        }
        Ok(false)
    }

    fn read_setup(&self, full: &GameFull) -> Option<Setup> {
        let is_us = |id: &Option<String>| id.as_deref() == Some(&self.bot_id);
        let our_color = if is_us(&full.white.id) {
            Color::White
        } else if is_us(&full.black.id) {
            Color::Black
        } else {
            self.log("We are not one of the players.");
            return None;
        };
        Some(Setup {
            initial_fen: full.initial_fen.clone(),
            our_color,
        })
    }

    async fn handle_state(&mut self, state: &GameState) -> Result<(), Error> {
        let Some(setup) = &self.setup else {
            return Ok(());
        };
        let game = match replay(&setup.initial_fen, &state.moves) {
            Ok(game) => game,
            Err(message) => {
                self.log(&message);
                return Ok(());
            }
        };

        // The state is also sent for other reasons, like a draw offer. So do not move twice.
        let is_our_turn = game.position().side_to_move() == setup.our_color;
        let is_answered = self.answered.as_ref() == Some(&state.moves);
        if !is_our_turn || is_answered || game.outcome().is_some() {
            return Ok(());
        }

        let time = state.clock(setup.our_color).time_for_move();
        let limits = Limits::time(time.min(self.max_time));
        let result = self.search(game, limits).await;
        let Some(best_move) = result.best_move else {
            return Ok(());
        };
        self.log(&format!(
            "Playing {best_move}, score {} at depth {}.",
            result.score, result.depth
        ));
        self.send_move(&best_move.to_string()).await?;
        self.answered = Some(state.moves.clone());
        Ok(())
    }

    /// Searches on a separate thread, so that other games can continue.
    async fn search(&mut self, game: Game, limits: Limits) -> SearchResult {
        let searcher = self.searcher.take();
        let task = tokio::task::spawn_blocking(move || {
            let mut searcher = searcher.unwrap_or_else(|| Searcher::new(DEFAULT_HASH_MEGABYTES));
            let result = searcher.search(&game, &limits, |_, _| ());
            (searcher, result)
        });
        let (searcher, result) = task.await.expect("The search should not panic.");
        self.searcher = Some(searcher);
        result
    }

    async fn send_move(&self, m: &str) -> Result<(), Error> {
        let mut backoff = Backoff::default();
        for attempt in 1.. {
            match self.client.make_move(&self.game_id, m).await {
                Ok(()) => break,
                Err(e) if e.is_temporary() => {
                    self.log(&format!("Unable to send {m}, {e}."));
                    // Connecting again tells us whether the move arrived.
                    if attempt == MOVE_ATTEMPTS {
                        return Err(e);
                    }
                    backoff.wait().await;
                }
                // This happens when the game ended while we were thinking. If so, then the next
                // message will tell.
                Err(e) => {
                    self.log(&format!("The move {m} was not accepted, {e}."));
                    break;
                }
            }
        }
        Ok(())
    }

    /// Prints the position if someone says "debug".
    async fn handle_chat(&self, chat: &ChatLine) {
        if chat.text != "debug" || chat.username.eq_ignore_ascii_case(&self.bot_id) {
            return;
        }
        self.log(&match &self.answered {
            Some(moves) => format!("Moves up to our last turn: {moves}"),
            None => "We did not move yet.".to_string(),
        });
        let reply = "Message received. Check the console.";
        let sent = self.client.send_chat(&self.game_id, &chat.room, reply);
        if let Err(e) = sent.await {
            self.log(&format!("Unable to answer in the chat, {e}."));
        }
    }
}

/// Lichess sends all moves every time. By starting over, we can never get out of sync.
fn replay(initial_fen: &str, moves: &str) -> Result<Game, String> {
    let mut game = match initial_fen {
        "startpos" => Game::default(),
        fen => Game::from_fen(fen).map_err(|e| format!("Unable to use the FEN `{fen}`: {e}."))?,
    };
    for m in moves.split_whitespace() {
        if !game.play_text(m) {
            return Err(format!("Lichess sent an illegal move `{m}`, in: {moves}"));
        }
    }
    Ok(game)
}
