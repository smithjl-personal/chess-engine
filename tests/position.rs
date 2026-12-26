mod common;

use chess_engine::chess_game::ChessGame;
use chess_engine::runtime_calculated_constants::Constants;
use common::*;

// Walks the move tree, checking the incremental state against a freshly imported copy.
fn walk(constants: &Constants, game: &mut ChessGame, depth: u32) {
    if depth == 0 {
        return;
    }

    for m in game.get_legal_moves().iter() {
        let hash = game.zobrist_hash;
        let pieces = game.piece_bitboards;
        let occupancies = game.occupancy_bitboards;
        let fen = game.export_fen();

        game.make_move(m, false);
        let after = game.export_fen();
        let fresh = game_from_fen(constants, &after);
        assert_eq!(game.zobrist_hash, fresh.zobrist_hash, "hash of {after}");
        assert_eq!(game.piece_bitboards, fresh.piece_bitboards, "{after}");
        assert_eq!(
            game.occupancy_bitboards, fresh.occupancy_bitboards,
            "{after}"
        );

        walk(constants, game, depth - 1);

        game.unmake_move(m);
        let name = m.move_to_str();
        assert_eq!(
            game.zobrist_hash, hash,
            "hash after undoing {name} in {fen}"
        );
        assert_eq!(game.piece_bitboards, pieces, "undoing {name} in {fen}");
        assert_eq!(
            game.occupancy_bitboards, occupancies,
            "undoing {name} in {fen}"
        );
        assert_eq!(game.export_fen(), fen, "undoing {name}");
    }
}

#[test]
fn make_and_unmake_keep_state_consistent() {
    let constants = Constants::new();
    for fen in ALL_POSITIONS {
        walk(&constants, &mut game_from_fen(&constants, fen), 2);
    }
}

#[test]
fn fen_round_trip() {
    let constants = Constants::new();
    let en_passant = "rnbqkbnr/p1pp1ppp/8/1p2pP2/8/8/PPPPP1PP/RNBQKBNR w KQkq e6 0 3";
    for fen in ALL_POSITIONS.into_iter().chain([en_passant]) {
        // The move counters are not exported.
        let expected = fen.split(' ').take(4).collect::<Vec<_>>().join(" ");
        assert_eq!(game_from_fen(&constants, fen).export_fen(), expected);
    }
}

#[test]
fn evaluation_is_symmetric() {
    let constants = Constants::new();
    let white_up = game_from_fen(&constants, "4k3/8/8/3p4/8/8/PP6/RNB1K3 w - - 0 1");
    let black_up = game_from_fen(&constants, "rnb1k3/pp6/8/8/3P4/8/8/4K3 w - - 0 1");
    assert_eq!(white_up.evaluate_board(), -black_up.evaluate_board());
}
