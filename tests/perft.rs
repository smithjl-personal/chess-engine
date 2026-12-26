mod common;

use chess_engine::runtime_calculated_constants::Constants;
use common::*;

// `expected[i]` is the node count at depth `i + 1`.
fn check(fen: &str, expected: &[u64]) {
    let constants = Constants::new();
    let mut game = game_from_fen(&constants, fen);
    for (i, nodes) in expected.iter().enumerate() {
        let depth = i as u32 + 1;
        assert_eq!(perft(&mut game, depth), *nodes, "depth {depth} of {fen}");
    }
}

#[test]
fn start_position() {
    check(START, &[20, 400, 8902]);
}

#[test]
fn kiwipete() {
    check(KIWIPETE, &[48, 2039, 97862]);
}

#[test]
fn position_3() {
    check(POSITION_3, &[14, 191, 2812, 43238]);
}

#[test]
fn position_4() {
    check(POSITION_4, &[6, 264, 9467]);
}

#[test]
fn position_6() {
    check(POSITION_6, &[46, 2079, 89890]);
}

// Deeper runs. Use `cargo test --release -- --include-ignored`.
#[test]
#[ignore = "slow without --release"]
fn start_position_deep() {
    check(START, &[20, 400, 8902, 197281, 4865609]);
}

#[test]
#[ignore = "slow without --release"]
fn position_3_deep() {
    check(POSITION_3, &[14, 191, 2812, 43238, 674624]);
}

#[test]
#[ignore = "slow without --release"]
fn position_4_deep() {
    check(POSITION_4, &[6, 264, 9467, 422333]);
}

#[test]
#[ignore = "slow without --release"]
fn position_6_deep() {
    check(POSITION_6, &[46, 2079, 89890, 3894594]);
}
