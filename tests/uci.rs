use std::io::Write;
use std::process::{Command, Stdio};

/// Sends commands to the engine, and returns everything it prints.
fn run(commands: &str) -> String {
    let mut process = Command::new(env!("CARGO_BIN_EXE_chess_engine"))
        .arg("uci")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    input.write_all(commands.as_bytes()).unwrap();
    drop(input);
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn best_moves(output: &str) -> Vec<&str> {
    let lines = output.lines();
    lines.filter_map(|l| l.strip_prefix("bestmove ")).collect()
}

#[test]
fn introduces_itself() {
    let output = run("uci\nisready\n");
    assert!(output.contains("id name "));
    assert!(output.contains("\nuciok"));
    assert!(output.contains("\nreadyok"));
}

#[test]
fn finds_mate() {
    let output = run("position startpos moves f2f3 e7e5 g2g4\ngo depth 3\n");
    assert_eq!(best_moves(&output), ["d8h4"]);
    assert!(output.contains("score mate 1 "), "{output}");

    let output = run("position fen 7k/8/8/8/8/8/R7/1R4K1 w - - 0 1\ngo depth 5\n");
    assert!(output.contains("score mate 2 "), "{output}");
}

#[test]
fn every_search_gives_one_move() {
    let output = run(
        "go infinite\nstop\ngo movetime 20\ngo wtime 100 btime 100 winc 0 binc 0\n\
         setoption name Hash value 1\nucinewgame\ngo depth 2\n",
    );
    assert_eq!(best_moves(&output).len(), 4, "{output}");
}

#[test]
fn bad_input_is_reported() {
    let output = run("position fen nonsense\nposition startpos moves e2e5\nhello\nisready\n");
    assert!(output.contains("invalid FEN"));
    assert!(output.contains("illegal move `e2e5`"));
    assert!(output.contains("readyok"));
}

#[test]
fn no_move_when_the_game_is_over() {
    let output = run("position startpos moves f2f3 e7e5 g2g4 d8h4\ngo depth 2\n");
    assert_eq!(best_moves(&output), ["0000"]);
}
