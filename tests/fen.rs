use chess_engine::board::{FenError, Position, START_FEN};
use chess_engine::types::Color;

fn parse(fen: &str) -> Result<Position, FenError> {
    fen.parse()
}

#[test]
fn round_trip() {
    for fen in [
        START_FEN,
        "rnbqkbnr/p1pp1ppp/8/1p2pP2/8/8/PPPPP1PP/RNBQKBNR w KQkq e6 0 3",
        "r3k2r/8/8/8/8/8/8/4K3 b kq - 12 34",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 99 120",
    ] {
        assert_eq!(parse(fen).unwrap().to_fen(), fen);
    }
}

#[test]
fn optional_fields_have_defaults() {
    assert_eq!(
        parse("4k3/8/8/8/8/8/8/4K3 b").unwrap().to_fen(),
        "4k3/8/8/8/8/8/8/4K3 b - - 0 1"
    );
}

#[test]
fn fields_that_do_not_match_the_board_are_ignored() {
    for (fen, expected) in [
        // The king or rook has already moved.
        (
            "4k3/8/8/8/8/8/8/K6R w KQkq - 0 1",
            "4k3/8/8/8/8/8/8/K6R w - - 0 1",
        ),
        (
            "4k3/8/8/8/8/8/8/4K2R w KQkq - 0 1",
            "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
        ),
        // There is no pawn that can capture en-passant, or that made a double push.
        (
            "4k3/8/8/8/4P3/8/8/4K3 b - e3 0 1",
            "4k3/8/8/8/4P3/8/8/4K3 b - - 0 1",
        ),
        (
            "4k3/8/8/5P2/8/8/8/4K3 w - e6 0 1",
            "4k3/8/8/5P2/8/8/8/4K3 w - - 0 1",
        ),
        (
            "4k3/8/8/8/8/8/8/4K3 w - h9 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        ),
    ] {
        assert_eq!(parse(fen).unwrap().to_fen(), expected);
    }
}

#[test]
fn invalid_positions_are_errors() {
    for (fen, error) in [
        ("", FenError::WrongSize),
        ("4k3/8/8/8/8/8/8 w - - 0 1", FenError::WrongSize),
        ("4k3/8/8/8/8/8/8/4K3/p7 w - - 0 1", FenError::WrongSize),
        ("4k3/8/8/8/8/8/8/4K3p w - - 0 1", FenError::WrongSize),
        (
            "4k3/8/8/8/8/8/8/4K2x w - - 0 1",
            FenError::UnknownPiece('x'),
        ),
        (
            "4k3/8/8/8/8/8/8/8 w - - 0 1",
            FenError::WrongKingCount(Color::White),
        ),
        (
            "3kk3/8/8/8/8/8/8/4K3 w - - 0 1",
            FenError::WrongKingCount(Color::Black),
        ),
        ("P3k3/8/8/8/8/8/8/4K3 w - - 0 1", FenError::PawnOnLastRank),
        ("4k3/8/8/8/8/8/8/4RK2 w - - 0 1", FenError::OpponentInCheck),
        (
            "4k3/8/8/8/8/8/8/4K3 x - - 0 1",
            FenError::UnknownSideToMove("x".to_string()),
        ),
    ] {
        assert_eq!(parse(fen), Err(error), "{fen}");
    }
}
