//! The Universal Chess Interface, which lets chess programs talk to the engine. See
//! <https://backscattering.de/chess/uci/>.

use crate::board::Position;
use crate::game::Game;
use crate::movegen::perft;
use crate::moves::Move;
use crate::search::{plies_to_mate, Clock, Limits, SearchResult, Searcher, DEFAULT_HASH_MEGABYTES};
use crate::types::Color;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MAX_HASH_MEGABYTES: usize = 4096;

/// Handles commands from standard input until `quit`, or until the input ends.
pub fn run() {
    let mut engine = Engine::new();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim() == "quit" {
            engine.stop_search();
            return;
        }
        engine.handle(&line);
    }
    engine.finish_search();
}

/// A search in the background, so that we can still respond to commands.
struct RunningSearch {
    thread: JoinHandle<Searcher>,
    stop: Arc<AtomicBool>,
    is_infinite: bool,
}

struct Engine {
    game: Game,
    /// `None` while a search is running, since that needs it.
    searcher: Option<Searcher>,
    running: Option<RunningSearch>,
}

impl Engine {
    fn new() -> Self {
        Engine {
            game: Game::default(),
            searcher: Some(Searcher::new(DEFAULT_HASH_MEGABYTES)),
            running: None,
        }
    }

    fn handle(&mut self, line: &str) {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("uci") => {
                println!("id name {}", env!("CARGO_PKG_NAME"));
                println!(
                    "option name Hash type spin default {DEFAULT_HASH_MEGABYTES} min 1 max {MAX_HASH_MEGABYTES}"
                );
                println!("uciok");
            }
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => {
                self.stop_search();
                if let Some(searcher) = &mut self.searcher {
                    searcher.clear();
                }
                self.game = Game::default();
            }
            Some("setoption") => self.set_option(words),
            Some("position") => match parse_position(words) {
                Ok(game) => {
                    self.stop_search();
                    self.game = game;
                }
                Err(message) => println!("info string {message}"),
            },
            Some("go") => self.go(words),
            Some("stop") => self.stop_search(),
            // Not part of UCI, but handy for debugging.
            Some("d") => println!(
                "{}\n{}",
                self.game.position(),
                self.game.position().to_fen()
            ),
            // Unknown commands should be ignored.
            _ => (),
        }
    }

    fn set_option(&mut self, words: SplitWhitespace) {
        let words: Vec<&str> = words.collect();
        match words[..] {
            ["name", name, "value", value] if name.eq_ignore_ascii_case("hash") => {
                match value.parse::<usize>() {
                    Ok(megabytes) => {
                        self.stop_search();
                        let megabytes = megabytes.clamp(1, MAX_HASH_MEGABYTES);
                        self.searcher = Some(Searcher::new(megabytes));
                    }
                    Err(_) => println!("info string invalid hash size `{value}`"),
                }
            }
            _ => println!("info string unknown option"),
        }
    }

    fn go(&mut self, words: SplitWhitespace) {
        self.stop_search();
        let go = GoCommand::parse(words, self.game.position().side_to_move());
        if let Some(depth) = go.perft {
            println!("{}", perft(&mut self.game.position().clone(), depth));
            return;
        }

        let game = self.game.clone();
        let mut searcher = self.searcher.take().expect("No search is running.");
        let limits = go.limits;
        let stop = limits.stop.clone();
        let is_infinite = limits.depth.is_none() && limits.time.is_none();
        let thread = thread::spawn(move || {
            let result = searcher.search(&game, &limits, |searcher, result| {
                print_info(searcher, game.position(), result);
            });
            // An infinite search may only end after a `stop`, even if there is nothing left to do.
            while is_infinite && !limits.stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            let best_move = result.best_move;
            println!(
                "bestmove {}",
                best_move.map_or("0000".to_string(), |m| m.to_string())
            );
            searcher
        });
        self.running = Some(RunningSearch {
            thread,
            stop,
            is_infinite,
        });
    }

    fn stop_search(&mut self) {
        if let Some(running) = &self.running {
            running.stop.store(true, Ordering::Relaxed);
        }
        self.finish_search();
    }

    /// Waits for the search to end by itself.
    fn finish_search(&mut self) {
        if let Some(running) = self.running.take() {
            if running.is_infinite {
                running.stop.store(true, Ordering::Relaxed);
            }
            self.searcher = Some(running.thread.join().expect("The search should not panic."));
        }
    }
}

fn parse_position(mut words: SplitWhitespace) -> Result<Game, String> {
    let mut game = match words.next() {
        Some("startpos") => Game::default(),
        Some("fen") => {
            let fen: Vec<&str> = words.clone().take_while(|word| *word != "moves").collect();
            Game::from_fen(&fen.join(" ")).map_err(|e| format!("invalid FEN: {e}"))?
        }
        _ => return Err("expected `startpos` or `fen`".to_string()),
    };
    for m in words.skip_while(|word| *word != "moves").skip(1) {
        if !game.play_text(m) {
            return Err(format!("illegal move `{m}`"));
        }
    }
    Ok(game)
}

#[derive(Default)]
struct GoCommand {
    limits: Limits,
    perft: Option<u32>,
}

impl GoCommand {
    fn parse(mut words: SplitWhitespace, us: Color) -> Self {
        let mut go = GoCommand::default();
        let mut clock: Option<Clock> = None;
        while let Some(word) = words.next() {
            // The remaining time can be negative.
            let mut number = || -> Option<u64> {
                let value = words.next()?.parse::<i64>().ok()?;
                Some(value.max(0) as u64)
            };
            match (word, us) {
                ("depth", _) => go.limits.depth = number().map(|n| n.clamp(1, 64) as u8),
                ("movetime", _) => go.limits.time = number().map(Duration::from_millis),
                ("perft", _) => go.perft = number().map(|n| n as u32),
                ("wtime", Color::White) | ("btime", Color::Black) => {
                    let remaining = Duration::from_millis(number().unwrap_or(0));
                    clock.get_or_insert_with(Clock::default).remaining = remaining;
                }
                ("winc", Color::White) | ("binc", Color::Black) => {
                    let increment = Duration::from_millis(number().unwrap_or(0));
                    clock.get_or_insert_with(Clock::default).increment = increment;
                }
                _ => (),
            }
        }
        if let (Some(clock), None) = (clock, go.limits.time) {
            go.limits.time = Some(clock.time_for_move());
        }
        go
    }
}

fn print_info(searcher: &Searcher, position: &Position, result: &SearchResult) {
    let score = match plies_to_mate(result.score) {
        // UCI counts in full moves, and rounds up when we are the one giving mate.
        Some(plies) => format!("mate {}", (plies + (plies > 0) as i32) / 2),
        None => format!("cp {}", result.score),
    };
    let line = result.best_move.map_or(Vec::new(), |m| {
        searcher.expected_line(position, m, result.depth)
    });
    let line: Vec<String> = line.iter().map(Move::to_string).collect();
    println!(
        "info depth {} score {score} nodes {} nps {} hashfull {} time {} pv {}",
        result.depth,
        result.nodes,
        result.nodes_per_second(),
        searcher.hash_permille(),
        result.time.as_millis(),
        line.join(" ")
    );
}
