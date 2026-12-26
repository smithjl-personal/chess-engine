//! Playing against the engine in the terminal.

use crate::game::{Game, Outcome};
use crate::movegen::legal_moves;
use crate::moves::Move;
use crate::search::{Limits, Searcher, DEFAULT_HASH_MEGABYTES};
use crate::types::Color;
use std::io::{self, Write};
use std::time::Duration;

const TIME_PER_MOVE: Duration = Duration::from_secs(5);

pub fn run(player: Color) -> io::Result<()> {
    let mut game = Game::default();
    let mut searcher = Searcher::new(DEFAULT_HASH_MEGABYTES);
    println!("Enter moves like `e2e4` or `e7e8q`. Other commands: `moves`, `fen` and `quit`.");

    loop {
        println!("\n{}\n", game.position());
        if let Some(outcome) = game.outcome() {
            println!("{}", describe(outcome, game.position().side_to_move()));
            return Ok(());
        }

        if game.position().side_to_move() == player {
            if !play_turn(&mut game)? {
                return Ok(());
            }
        } else {
            println!("Thinking...");
            let result = searcher.search(&game, &Limits::time(TIME_PER_MOVE), |_, _| ());
            let m = result.best_move.expect("The game is not over.");
            println!("The engine plays {m}.");
            game.play(m);
        }
    }
}

/// Asks for a move until we get a legal one. Returns false if the player wants to quit.
fn play_turn(game: &mut Game) -> io::Result<bool> {
    loop {
        print!("Your move: ");
        io::stdout().flush()?;
        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            return Ok(false);
        }
        match input.trim() {
            "" => (),
            "quit" => return Ok(false),
            "fen" => println!("{}", game.position().to_fen()),
            "moves" => {
                let moves = legal_moves(game.position());
                let moves: Vec<String> = moves.iter().map(Move::to_string).collect();
                println!("{}", moves.join(" "));
            }
            text if game.play_text(text) => return Ok(true),
            text => println!("`{text}` is not a legal move. Enter `moves` to see all of them."),
        }
    }
}

fn describe(outcome: Outcome, side_to_move: Color) -> String {
    match outcome {
        Outcome::Checkmate => format!("Checkmate, {:?} wins.", !side_to_move),
        Outcome::Stalemate => "Draw by stalemate.".to_string(),
        Outcome::Repetition => "Draw by repetition.".to_string(),
        Outcome::FiftyMoveRule => "Draw by the 50-move rule.".to_string(),
        Outcome::InsufficientMaterial => "Draw by insufficient material.".to_string(),
    }
}
