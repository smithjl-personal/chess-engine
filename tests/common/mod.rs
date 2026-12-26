// Helpers shared by the integration tests. Not every test file uses all of them.
#![allow(dead_code)]

use chess_engine::chess_game::ChessGame;
use chess_engine::color::Color;
use chess_engine::runtime_calculated_constants::Constants;

// Standard perft positions, see https://www.chessprogramming.org/Perft_Results.
pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
pub const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
pub const POSITION_3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
pub const POSITION_4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
pub const POSITION_5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
pub const POSITION_6: &str =
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";

pub const ALL_POSITIONS: [&str; 6] = [
    START, KIWIPETE, POSITION_3, POSITION_4, POSITION_5, POSITION_6,
];

pub fn game_from_fen<'a>(constants: &'a Constants, fen: &str) -> ChessGame<'a> {
    let mut game = ChessGame::new(constants);
    game.import_fen(fen).expect("Test FEN should be valid.");
    game.set_legal_moves(None);
    game
}

pub fn side_to_move(game: &ChessGame) -> Color {
    if game.white_to_move {
        Color::White
    } else {
        Color::Black
    }
}

// Counts the leaf nodes of the legal move tree.
pub fn perft(game: &mut ChessGame, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let moves = game.get_legal_moves();
    if depth == 1 {
        return moves.len() as u64;
    }

    let mut nodes = 0;
    for m in moves.iter() {
        game.make_move(m, false);
        nodes += perft(game, depth - 1);
        game.unmake_move(m);
    }
    nodes
}
