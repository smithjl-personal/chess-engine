use chess_engine::types::Color;
use chess_engine::{bench, lichess, play, uci};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: chess_engine [command]

Commands:
  lichess              Play on Lichess, this is the default
  uci                  Talk to a chess program, using the UCI protocol
  play [white|black]   Play against the engine in the terminal
  bench [depth]        Measure the speed of the search";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        [] | ["lichess"] => run_lichess(),
        ["uci"] => {
            uci::run();
            Ok(())
        }
        ["play"] | ["play", "white"] => play::run(Color::White).map_err(|e| e.to_string()),
        ["play", "black"] => play::run(Color::Black).map_err(|e| e.to_string()),
        ["bench"] => {
            bench::run(6);
            Ok(())
        }
        ["bench", depth] => match depth.parse() {
            Ok(depth @ 1..=64) => {
                bench::run(depth);
                Ok(())
            }
            _ => Err("The depth has to be between 1 and 64.".to_string()),
        },
        _ => Err(USAGE.to_string()),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run_lichess() -> Result<(), String> {
    let token = std::env::var("LICHESS_BOT_API_TOKEN")
        .map_err(|e| format!("Unable to read the variable LICHESS_BOT_API_TOKEN: {e}."))?;
    let config = lichess::Config::load(Path::new("config.toml"))?;
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(lichess::run(lichess::LICHESS_URL, &token, config))
}
