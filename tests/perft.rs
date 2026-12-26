//! Checks the move generator against known results, see
//! <https://www.chessprogramming.org/Perft_Results>.

use chess_engine::board::{Position, START_FEN};
use chess_engine::movegen::{legal_moves, perft};

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const POSITION_3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const POSITION_4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
const POSITION_5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
const POSITION_6: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";

const ALL: [&str; 6] = [
    START_FEN, KIWIPETE, POSITION_3, POSITION_4, POSITION_5, POSITION_6,
];

/// `expected[i]` is the node count at depth `i + 1`.
fn check(fen: &str, expected: &[u64]) {
    let mut position: Position = fen.parse().unwrap();
    for (depth, nodes) in (1..).zip(expected) {
        assert_eq!(
            perft(&mut position, depth),
            *nodes,
            "depth {depth} of {fen}"
        );
    }
}

#[test]
fn start_position() {
    check(START_FEN, &[20, 400, 8_902, 197_281]);
}

#[test]
fn kiwipete() {
    check(KIWIPETE, &[48, 2_039, 97_862]);
}

#[test]
fn position_3() {
    check(POSITION_3, &[14, 191, 2_812, 43_238]);
}

#[test]
fn position_4() {
    check(POSITION_4, &[6, 264, 9_467]);
}

#[test]
fn position_5() {
    check(POSITION_5, &[44, 1_486, 62_379]);
}

#[test]
fn position_6() {
    check(POSITION_6, &[46, 2_079, 89_890]);
}

// Deeper runs. Use `cargo test --release -- --include-ignored`.
#[test]
#[ignore = "slow without --release"]
fn all_positions_deep() {
    check(START_FEN, &[20, 400, 8_902, 197_281, 4_865_609]);
    check(KIWIPETE, &[48, 2_039, 97_862, 4_085_603]);
    check(POSITION_3, &[14, 191, 2_812, 43_238, 674_624, 11_030_083]);
    check(POSITION_4, &[6, 264, 9_467, 422_333, 15_833_292]);
    check(POSITION_5, &[44, 1_486, 62_379, 2_103_487]);
    check(POSITION_6, &[46, 2_079, 89_890, 3_894_594]);
}

#[test]
fn castling_is_not_allowed_while_in_check() {
    let castles = |fen: &str| {
        let moves = legal_moves(&fen.parse().unwrap());
        moves.iter().filter(|m| m.is_castle()).count()
    };
    assert_eq!(castles("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1"), 2);
    assert_eq!(castles("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1"), 0);
    assert_eq!(castles("r3k2r/8/8/8/8/8/8/4R1K1 b kq - 0 1"), 0);
    // The rook passing an attacked square is fine, the king is not.
    assert_eq!(castles("1r2k3/8/8/8/8/8/8/R3K3 w Q - 0 1"), 1);
    assert_eq!(castles("3rk3/8/8/8/8/8/8/R3K3 w Q - 0 1"), 0);
}

/// Checks that the board stays the same as a freshly parsed one, and that moves can be undone.
fn walk(position: &mut Position, depth: u32) {
    if depth == 0 {
        return;
    }
    for m in legal_moves(position).iter() {
        let before = position.clone();
        let undo = position.make_move(*m);
        assert_eq!(*position, position.to_fen().parse().unwrap(), "after {m}");
        walk(position, depth - 1);
        position.unmake_move(*m, undo);
        assert_eq!(*position, before, "after undoing {m}");
    }
}

#[test]
fn moves_keep_the_board_consistent() {
    for fen in ALL {
        walk(&mut fen.parse().unwrap(), 2);
    }
}
