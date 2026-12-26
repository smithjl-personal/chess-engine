//! Reading and writing positions as FEN.

use super::{zobrist, CastleSquares, CastlingRights, Position};
use crate::bitboard::Bitboard;
use crate::types::{Color, Piece, PieceType, Square};
use std::fmt;
use std::str::FromStr;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Debug, PartialEq, Eq)]
pub enum FenError {
    /// The board needs 8 ranks of 8 squares.
    WrongSize,
    UnknownPiece(char),
    UnknownSideToMove(String),
    WrongKingCount(Color),
    PawnOnLastRank,
    /// The side to move could capture the king.
    OpponentInCheck,
}

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            FenError::WrongSize => write!(f, "the board must have 8 ranks of 8 squares"),
            FenError::UnknownPiece(c) => write!(f, "unknown piece `{c}`"),
            FenError::UnknownSideToMove(s) => {
                write!(f, "side to move must be `w` or `b`, not `{s}`")
            }
            FenError::WrongKingCount(color) => write!(f, "{color:?} must have exactly 1 king"),
            FenError::PawnOnLastRank => write!(f, "pawns cannot be on the first or last rank"),
            FenError::OpponentInCheck => write!(f, "the side to move could capture the king"),
        }
    }
}

impl std::error::Error for FenError {}

impl Default for Position {
    fn default() -> Self {
        START_FEN.parse().expect("The starting position is valid.")
    }
}

impl FromStr for Position {
    type Err = FenError;

    /// Everything after the side to move is optional. Castling rights and en-passant squares that
    /// do not match the board are ignored.
    fn from_str(fen: &str) -> Result<Self, FenError> {
        let mut fields = fen.split_whitespace();
        let mut position = Position::empty();

        parse_board(&mut position, fields.next().unwrap_or_default())?;

        match fields.next().unwrap_or_default() {
            "w" => (),
            "b" => {
                position.side_to_move = Color::Black;
                position.hash ^= zobrist::black_to_move();
            }
            other => return Err(FenError::UnknownSideToMove(other.to_string())),
        }

        validate(&position)?;

        let mut rights = CastlingRights::NONE;
        for (color, side) in fields
            .next()
            .unwrap_or_default()
            .chars()
            .filter_map(CastlingRights::from_letter)
        {
            let squares = CastleSquares::new(color, side);
            let king = Piece::new(color, PieceType::King);
            let rook = Piece::new(color, PieceType::Rook);
            if position.piece_at(squares.king_from) == Some(king)
                && position.piece_at(squares.rook_from) == Some(rook)
            {
                rights.add(color, side);
            }
        }
        position.hash ^= zobrist::castling(position.castling) ^ zobrist::castling(rights);
        position.castling = rights;

        let en_passant = fields.next().and_then(|field| field.parse().ok());
        position.set_en_passant(en_passant.filter(|s| was_just_skipped(&position, *s)));

        if let Some(clock) = fields.next().and_then(|field| field.parse().ok()) {
            position.halfmove_clock = clock;
        }
        if let Some(number) = fields.next().and_then(|field| field.parse::<u16>().ok()) {
            position.fullmove_number = number.max(1);
        }

        Ok(position)
    }
}

fn parse_board(position: &mut Position, board: &str) -> Result<(), FenError> {
    let mut row_count = 0;
    for (row, text) in board.split('/').enumerate() {
        let mut file = 0;
        for c in text.chars() {
            if let Some(empty_squares) = c.to_digit(10) {
                file += empty_squares as usize;
                continue;
            }

            let piece = Piece::from_char(c).ok_or(FenError::UnknownPiece(c))?;
            if row >= 8 || file >= 8 {
                return Err(FenError::WrongSize);
            }
            position.put_piece(piece, Square::new(row * 8 + file));
            file += 1;
        }
        if file != 8 {
            return Err(FenError::WrongSize);
        }
        row_count += 1;
    }

    if row_count != 8 {
        return Err(FenError::WrongSize);
    }
    Ok(())
}

/// The move generator depends on these, it would panic otherwise.
fn validate(position: &Position) -> Result<(), FenError> {
    for color in Color::ALL {
        if position.pieces(color, PieceType::King).count() != 1 {
            return Err(FenError::WrongKingCount(color));
        }
    }

    let last_ranks = Bitboard::from_rank(0) | Bitboard::from_rank(7);
    if !(position.by_type(PieceType::Pawn) & last_ranks).is_empty() {
        return Err(FenError::PawnOnLastRank);
    }

    if position.is_king_attacked(!position.side_to_move) {
        return Err(FenError::OpponentInCheck);
    }
    Ok(())
}

/// Whether the opponent's last move could have been a double pawn push over this square.
fn was_just_skipped(position: &Position, square: Square) -> bool {
    let them = !position.side_to_move;
    let skipped_rank = match them {
        Color::White => 2,
        Color::Black => 5,
    };
    let pawn = Piece::new(them, PieceType::Pawn);
    square.rank() == skipped_rank
        && position.piece_at(square).is_none()
        && square.forward(them).and_then(|s| position.piece_at(s)) == Some(pawn)
}

impl Position {
    pub fn to_fen(&self) -> String {
        let mut fen = String::new();
        for row in 0..8 {
            if row > 0 {
                fen.push('/');
            }
            let mut empty_squares = 0;
            for file in 0..8 {
                match self.piece_at(Square::new(row * 8 + file)) {
                    None => empty_squares += 1,
                    Some(piece) => {
                        if empty_squares > 0 {
                            fen += &empty_squares.to_string();
                            empty_squares = 0;
                        }
                        fen.push(piece.to_char());
                    }
                }
            }
            if empty_squares > 0 {
                fen += &empty_squares.to_string();
            }
        }

        let side = match self.side_to_move {
            Color::White => 'w',
            Color::Black => 'b',
        };
        let en_passant = self
            .en_passant
            .map_or("-".to_string(), |square| square.to_string());
        fen + &format!(
            " {side} {} {en_passant} {} {}",
            self.castling, self.halfmove_clock, self.fullmove_number
        )
    }
}
