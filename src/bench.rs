//! A fixed workload, to measure how changes affect the search.

use crate::board::START_FEN;
use crate::game::Game;
use crate::search::{Limits, Searcher, DEFAULT_HASH_MEGABYTES};
use std::time::Duration;

const POSITIONS: [&str; 8] = [
    START_FEN,
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
    "2rq1rk1/pp1bppbp/2np1np1/8/3NP3/1BN1BP2/PPPQ2PP/2KR3R b - - 8 11",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
    "8/5pk1/4p1p1/3pP2p/3P1P1P/2r3P1/4R1K1/8 w - - 0 40",
];

/// Fewer nodes means better pruning, more nodes per second means faster code.
pub fn run(depth: u8) {
    let (mut nodes, mut time) = (0, Duration::ZERO);
    for fen in POSITIONS {
        let game = Game::from_fen(fen).expect("The bench positions are valid.");
        let mut searcher = Searcher::new(DEFAULT_HASH_MEGABYTES);
        let result = searcher.search(&game, &Limits::depth(depth), |_, _| ());
        nodes += result.nodes;
        time += result.time;
    }
    let nodes_per_second = (nodes as f64 / time.as_secs_f64()) as u64;
    println!("Depth {depth}: {nodes} nodes in {time:.2?}, {nodes_per_second} nodes per second.");
}
