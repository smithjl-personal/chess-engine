use super::*;
use crate::board::START_FEN;
use std::sync::atomic::Ordering;

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const MIDDLEGAME: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 b - - 0 10";
const ENDGAME: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const POSITIONS: [&str; 4] = [START_FEN, KIWIPETE, MIDDLEGAME, ENDGAME];

fn game(fen: &str) -> Game {
    Game::from_fen(fen).unwrap()
}

/// The same search without any pruning or cutoffs, so there is little that can go wrong.
fn reference(searcher: &mut Searcher, position: &mut Position, depth: u8, ply: usize) -> Score {
    if depth == 0 {
        return searcher.negamax(position, 0, ply, -INFINITY, INFINITY);
    }
    let moves = legal_moves(position);
    assert!(!moves.is_empty(), "Only meant for positions without mates.");
    let mut best = -INFINITY;
    for m in moves.iter() {
        let undo = position.make_move(*m);
        best = best.max(-reference(searcher, position, depth - 1, ply + 1));
        position.unmake_move(*m, undo);
    }
    best
}

#[test]
fn pruning_does_not_change_the_score() {
    // The reference is very slow in positions with many captures.
    for (fen, max_depth) in [(START_FEN, 3), (KIWIPETE, 1), (MIDDLEGAME, 2), (ENDGAME, 4)] {
        for depth in 1..=max_depth {
            let mut position = game(fen).position().clone();
            let expected = reference(&mut Searcher::new(1), &mut position, depth, 0);
            let result = Searcher::new(16).search(&game(fen), &Limits::depth(depth), |_, _| ());
            assert_eq!(result.score, expected, "depth {depth} of {fen}");
        }
    }
}

// A narrow window stores a bound. That must not be mistaken for the real score later on.
#[test]
fn bounds_are_not_used_as_exact_scores() {
    for fen in POSITIONS {
        let mut position = game(fen).position().clone();
        // The root ignores the table, so pretend to be one move further.
        let (depth, ply) = (2, 1);
        let score = Searcher::new(1).negamax(&mut position, depth, ply, -INFINITY, INFINITY);
        for (alpha, beta) in [(-300, -200), (-20, -10), (10, 20), (200, 300)] {
            let mut searcher = Searcher::new(1);
            searcher.negamax(&mut position, depth, ply, score + alpha, score + beta);
            let again = searcher.negamax(&mut position, depth, ply, -INFINITY, INFINITY);
            assert_eq!(again, score, "after ({alpha}, {beta}) in {fen}");
        }
    }
}

#[test]
fn plays_the_fastest_mate() {
    for (fen, plies) in [
        ("7k/8/5KQ1/8/8/8/8/8 w - - 0 1", 1),
        ("8/8/8/8/8/5kq1/8/7K b - - 0 1", 1),
        ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 3),
    ] {
        let mut game = game(fen);
        let mut searcher = Searcher::new(1);
        for ply in 0..plies {
            let result = searcher.search(&game, &Limits::depth(6), |_, _| ());
            let left = plies - ply;
            let expected = if ply % 2 == 0 { left } else { -left };
            assert_eq!(plies_to_mate(result.score), Some(expected), "{fen}");
            game.play(result.best_move.unwrap());
        }
        assert_eq!(game.outcome(), Some(crate::game::Outcome::Checkmate));
    }
}

#[test]
fn stops_when_the_time_is_up() {
    for fen in POSITIONS {
        let game = game(fen);
        let start = Instant::now();
        let limits = Limits::time(Duration::from_millis(100));
        let result = Searcher::new(1).search(&game, &limits, |_, _| ());
        assert!(start.elapsed() < Duration::from_millis(600));
        assert!(legal_moves(game.position()).contains(&result.best_move.unwrap()));
    }
}

#[test]
fn always_has_a_move_even_when_stopped_right_away() {
    let limits = Limits::time(Duration::ZERO);
    limits.stop.store(true, Ordering::Relaxed);
    let result = Searcher::new(1).search(&game(KIWIPETE), &limits, |_, _| ());
    assert!(result.best_move.is_some());
}

#[test]
fn no_move_when_the_game_is_over() {
    let mated = "R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1";
    let result = Searcher::new(1).search(&game(mated), &Limits::depth(3), |_, _| ());
    assert_eq!(result.best_move, None);
    assert_eq!(result.score, -MATE);
}

#[test]
fn does_not_stop_in_the_middle_of_an_exchange() {
    // The queen can take a protected pawn, which only looks good at first sight.
    let fen = "4k3/2p5/3p4/8/8/8/3Q4/4K3 w - - 0 1";
    let result = Searcher::new(1).search(&game(fen), &Limits::depth(1), |_, _| ());
    assert_ne!(result.best_move.unwrap().to_string(), "d2d6");
}

#[test]
fn recognizes_draws() {
    for (fen, reason) in [
        // White is far behind, but can keep giving checks on e8 and h5.
        ("6k1/6p1/8/7Q/8/8/qr6/7K w - - 0 1", "perpetual check"),
        ("4k3/8/8/8/8/8/8/R3K3 w - - 99 80", "50-move rule"),
        ("4k3/8/8/8/8/8/8/3NK3 w - - 0 1", "insufficient material"),
    ] {
        let result = Searcher::new(1).search(&game(fen), &Limits::depth(6), |_, _| ());
        assert_eq!(result.score, DRAW, "{reason}");
    }
}

#[test]
fn mate_beats_the_fifty_move_rule() {
    let fen = "7k/8/5KQ1/8/8/8/8/8 w - - 99 80";
    let result = Searcher::new(1).search(&game(fen), &Limits::depth(3), |_, _| ());
    assert_eq!(result.score, MATE - 1);
}

#[test]
fn wins_basic_endgames() {
    for fen in [
        "8/8/8/4k3/8/8/8/R3K3 w - - 0 1",
        "8/8/8/4k3/8/8/8/1Q2K3 w - - 0 1",
        "8/8/8/4K3/8/8/8/r3k3 b - - 0 1",
    ] {
        let mut game = game(fen);
        let mut searcher = Searcher::new(16);
        while game.outcome().is_none() {
            let result = searcher.search(&game, &Limits::depth(7), |_, _| ());
            game.play(result.best_move.unwrap());
        }
        assert_eq!(
            game.outcome(),
            Some(crate::game::Outcome::Checkmate),
            "{fen}"
        );
    }
}
