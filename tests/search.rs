mod common;

use chess_engine::chess_game::ChessGame;
use chess_engine::lichess::move_time_budget;
use chess_engine::runtime_calculated_constants::Constants;
use chess_engine::transposition_table_entry::{
    TranspositionTableEntry, TranspositionTableNodeType,
};
use common::*;
use std::time::{Duration, Instant};

// Plain alpha-beta with the same rules as the engine, but without a transposition table.
fn reference(game: &mut ChessGame, depth: u32, mut alpha: i64, mut beta: i64) -> i64 {
    let moves = game.get_legal_moves();
    assert!(!moves.is_empty(), "Only meant for positions without mates.");
    if depth == 0 {
        return game.evaluate_board();
    }

    let white = game.white_to_move;
    let mut best = if white { i64::MIN } else { i64::MAX };
    for m in moves.iter() {
        game.make_move(m, false);
        let value = reference(game, depth - 1, alpha, beta);
        game.unmake_move(m);
        if white {
            best = best.max(value);
            alpha = alpha.max(best);
        } else {
            best = best.min(value);
            beta = beta.min(best);
        }
        if alpha > beta {
            break;
        }
    }
    best
}

fn entry_for<'a>(game: &'a ChessGame) -> Option<&'a TranspositionTableEntry> {
    game.transposition_table
        .values()
        .find(|entry| entry.zobrist_hash == game.zobrist_hash)
}

#[test]
fn full_window_search_is_stored_as_exact() {
    let constants = Constants::new();
    for fen in [START, KIWIPETE, POSITION_3, POSITION_6] {
        for depth in 1..=3 {
            let mut game = game_from_fen(&constants, fen);
            let (evaluation, _) = game.minimax(depth, i64::MIN, i64::MAX);
            let expected = reference(
                &mut game_from_fen(&constants, fen),
                depth,
                i64::MIN,
                i64::MAX,
            );
            assert_eq!(evaluation, expected, "depth {depth} of {fen}");

            let entry = entry_for(&game).expect("The root should be stored.");
            assert_eq!(entry.evaluation, expected);
            assert!(matches!(entry.node_type, TranspositionTableNodeType::Exact));
        }
    }
}

// Searches with a narrow window first, which stores a bound for the root. The bound must not be
// mistaken for the real value by a later search with a wider window.
#[test]
fn stored_bounds_are_not_used_as_exact_values() {
    let constants = Constants::new();
    let black_to_move = "rnbqkbnr/pppppppp/8/8/8/2N5/PPPPPPPP/R1BQKBNR b KQkq - 1 1";
    for fen in [START, black_to_move, KIWIPETE, POSITION_3, POSITION_6] {
        let depth = 2;
        let value = reference(
            &mut game_from_fen(&constants, fen),
            depth,
            i64::MIN,
            i64::MAX,
        );
        for (alpha, beta) in [
            (value + 200, value + 300),
            (value - 300, value - 200),
            (value + 10, value + 20),
            (value - 20, value - 10),
        ] {
            let mut game = game_from_fen(&constants, fen);
            game.minimax(depth, alpha, beta);

            // Finite, but wide enough to contain every bound.
            let (evaluation, _) = game.minimax(depth, -100_000, 100_000);
            assert_eq!(evaluation, value, "after ({alpha}, {beta}) in {fen}");
        }
    }
}

fn assert_mates_in(fen: &str, moves_to_mate: usize, depth: u32) {
    let constants = Constants::new();
    let mut game = game_from_fen(&constants, fen);
    let attacker_is_white = game.white_to_move;

    // The table is kept between moves, like in a real game.
    for ply in 0..moves_to_mate * 2 - 1 {
        assert!(!game.legal_moves.is_empty(), "Ended early: {fen}");
        let (evaluation, best_move) = game.minimax(depth, i64::MIN, i64::MAX);
        assert_eq!(evaluation > 0, attacker_is_white, "ply {ply} of {fen}");
        game.make_move(&best_move.expect("There are legal moves."), true);
    }
    assert!(game.is_checkmate(), "No mate in {moves_to_mate}: {fen}");
}

#[test]
fn plays_the_fastest_mate() {
    for depth in 1..=5 {
        assert_mates_in("7k/8/5KQ1/8/8/8/8/8 w - - 0 1", 1, depth);
        assert_mates_in("8/8/8/8/8/5kq1/8/7K b - - 0 1", 1, depth);
    }
    // Two rooks, mate in 2.
    for depth in 3..=5 {
        assert_mates_in("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 2, depth);
    }
}

#[test]
fn search_stops_when_the_time_is_up() {
    let constants = Constants::new();
    for fen in ALL_POSITIONS {
        let mut game = game_from_fen(&constants, fen);
        let (hash, pieces) = (game.zobrist_hash, game.piece_bitboards);
        let legal_moves = game.legal_moves.clone();

        let start = Instant::now();
        let (_, best_move) = game.iterative_deepening_minimax(Duration::from_millis(200));
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_millis(700),
            "{elapsed:?} for {fen}"
        );

        // Stopping halfway must not leave any moves on the board.
        assert!(legal_moves.contains(&best_move.unwrap()));
        assert_eq!(game.zobrist_hash, hash);
        assert_eq!(game.piece_bitboards, pieces);
        assert_eq!(game.legal_moves, legal_moves);
        assert_eq!(
            game.export_fen(),
            game_from_fen(&constants, fen).export_fen()
        );
    }
}

#[test]
fn finds_a_move_without_any_time() {
    let constants = Constants::new();
    let mut game = game_from_fen(&constants, KIWIPETE);
    let (_, best_move) = game.iterative_deepening_minimax(Duration::ZERO);
    assert!(best_move.is_some());
}

#[test]
fn timed_search_stops_early_with_the_fastest_mate() {
    let constants = Constants::new();
    let mut game = game_from_fen(&constants, "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1");
    let start = Instant::now();
    for _ in 0..3 {
        let (_, best_move) = game.iterative_deepening_minimax(Duration::from_secs(20));
        game.make_move(&best_move.unwrap(), true);
    }
    assert!(game.is_checkmate());
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn time_budget_depends_on_the_clock() {
    // Plenty of time, including the huge value used for games without a clock.
    assert_eq!(move_time_budget(900_000, 10_000), Duration::from_secs(5));
    assert_eq!(move_time_budget(i32::MAX as u32, 0), Duration::from_secs(5));
    // Bullet.
    assert_eq!(move_time_budget(60_000, 0), Duration::from_secs(2));
    // Almost out of time, a large increment must not make us lose on time.
    assert_eq!(move_time_budget(1_000, 10_000), Duration::from_millis(250));
    assert_eq!(move_time_budget(0, 0), Duration::ZERO);
}
