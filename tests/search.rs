mod common;

use chess_engine::chess_game::ChessGame;
use chess_engine::runtime_calculated_constants::Constants;
use chess_engine::transposition_table_entry::{
    TranspositionTableEntry, TranspositionTableNodeType,
};
use common::*;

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
