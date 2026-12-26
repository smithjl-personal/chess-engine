//! Plays a match between two UCI engines, to find out if a change made the engine stronger.
//!
//! `cargo run --release --example match_engines -- "./new uci" "./old uci" 200 50 4`
//!
//! The numbers are the amount of games, milliseconds per move, and games at the same time. Every
//! random opening is played twice, so that both engines get to play each side.

use chess_engine::eval::evaluate;
use chess_engine::game::{Game, Outcome};
use chess_engine::movegen::legal_moves;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

const OPENING_PLIES: usize = 8;
const MAX_PLIES: usize = 400;

struct Engine {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Engine {
    fn start(command: &str) -> Self {
        let mut words = command.split_whitespace();
        let mut process = Command::new(words.next().expect("The command is empty."))
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Unable to start the engine.");
        let input = process.stdin.take().unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        Engine {
            process,
            input,
            output,
        }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.input, "{line}").expect("The engine stopped.");
    }

    fn best_move(&mut self, opening: &str, moves: &[String], milliseconds: u64) -> String {
        self.send(&format!("position fen {opening} moves {}", moves.join(" ")));
        self.send(&format!("go movetime {milliseconds}"));
        loop {
            let mut line = String::new();
            let length = self.output.read_line(&mut line).unwrap();
            assert!(length > 0, "The engine stopped during a search.");
            if let Some(m) = line.strip_prefix("bestmove ") {
                return m.split_whitespace().next().unwrap().to_string();
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "quit");
        let _ = self.process.wait();
    }
}

/// Plays random moves, until that gives a position that is reasonably equal.
fn random_opening(seed: usize) -> String {
    let mut state = (seed as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15);
    loop {
        let mut game = Game::default();
        for _ in 0..OPENING_PLIES {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let moves = legal_moves(game.position());
            if moves.is_empty() {
                break;
            }
            game.play(moves[(state % moves.len() as u64) as usize]);
        }
        if game.outcome().is_none() && evaluate(game.position()).abs() < 100 {
            return game.position().to_fen();
        }
    }
}

/// Returns the winner: 0 for the engine that moves first, 1 for the other, or `None` for a draw.
fn play(opening: &str, engines: [&mut Engine; 2], milliseconds: u64) -> Option<usize> {
    let mut game = Game::from_fen(opening).unwrap();
    let mut moves = Vec::new();
    let [first, second] = engines;
    first.send("ucinewgame");
    second.send("ucinewgame");
    for ply in 0..MAX_PLIES {
        match game.outcome() {
            Some(Outcome::Checkmate) => return Some(1 - ply % 2),
            Some(_) => return None,
            None => (),
        }
        let engine = if ply % 2 == 0 {
            &mut *first
        } else {
            &mut *second
        };
        let m = engine.best_move(opening, &moves, milliseconds);
        if !game.play_text(&m) {
            println!("Illegal move {m} in {}", game.position().to_fen());
            return Some(1 - ply % 2);
        }
        moves.push(m);
    }
    None
}

fn elo(score: f64) -> f64 {
    -400.0 * (1.0 / score.clamp(0.001, 0.999) - 1.0).log10()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [first, second, games, milliseconds, threads] = &args[..] else {
        eprintln!("Usage: match_engines <engine> <engine> <games> <milliseconds> <threads>");
        std::process::exit(1);
    };
    let games: usize = games.parse().expect("Invalid number of games.");
    let milliseconds: u64 = milliseconds.parse().expect("Invalid time per move.");
    let threads: usize = threads.parse().expect("Invalid number of threads.");

    let next_game = AtomicUsize::new(0);
    // Wins, draws and losses of the first engine.
    let results = Mutex::new([0usize; 3]);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let (mut a, mut b) = (Engine::start(first), Engine::start(second));
                loop {
                    let index = next_game.fetch_add(1, Ordering::Relaxed);
                    if index >= games {
                        break;
                    }
                    let opening = random_opening(index / 2);
                    let a_starts = index % 2 == 0;
                    let winner = if a_starts {
                        play(&opening, [&mut a, &mut b], milliseconds)
                    } else {
                        play(&opening, [&mut b, &mut a], milliseconds).map(|w| 1 - w)
                    };
                    let slot = match winner {
                        Some(0) => 0,
                        None => 1,
                        Some(_) => 2,
                    };
                    results.lock().unwrap()[slot] += 1;
                }
            });
        }
    });

    let [wins, draws, losses] = results.into_inner().unwrap();
    let count = games as f64;
    let score = (wins as f64 + draws as f64 / 2.0) / count;
    let variance = (wins as f64 * (1.0 - score).powi(2)
        + draws as f64 * (0.5 - score).powi(2)
        + losses as f64 * score.powi(2))
        / count;
    let margin = 1.96 * (variance / count).sqrt();
    println!("+{wins} ={draws} -{losses}, score {:.1}%", score * 100.0);
    println!(
        "Elo difference {:+.0}, 95% confidence between {:+.0} and {:+.0}",
        elo(score),
        elo(score - margin),
        elo(score + margin)
    );
}
