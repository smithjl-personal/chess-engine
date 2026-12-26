//! The board: where the pieces are, and how moves change that.

mod castling;
mod fen;
mod zobrist;

pub use castling::{CastleSide, CastleSquares, CastlingRights};
pub use fen::{FenError, START_FEN};

use crate::bitboard::Bitboard;
use crate::movegen::attacks;
use crate::moves::{Move, MoveKind};
use crate::types::{Color, Piece, PieceType, Square};
use std::fmt;

/// Everything there is to know about a position, except for the moves that led to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    by_type: [Bitboard; 6],
    by_color: [Bitboard; 2],
    /// The same information as the bitboards, but faster to look up by square.
    squares: [Option<Piece>; 64],
    side_to_move: Color,
    castling: CastlingRights,
    /// The square a pawn just skipped, but only if there is a pawn that could capture it.
    en_passant: Option<Square>,
    /// Half moves since the last capture or pawn move, for the 50-move rule.
    halfmove_clock: u16,
    fullmove_number: u16,
    hash: u64,
}

/// What is needed to take back a move, besides the move itself.
#[derive(Clone, Debug)]
pub struct Undo {
    captured: Option<Piece>,
    castling: CastlingRights,
    en_passant: Option<Square>,
    halfmove_clock: u16,
    hash: u64,
}

impl Position {
    /// An empty board. Only useful as a starting point, since there are no kings.
    fn empty() -> Self {
        Position {
            by_type: [Bitboard::EMPTY; 6],
            by_color: [Bitboard::EMPTY; 2],
            squares: [None; 64],
            side_to_move: Color::White,
            castling: CastlingRights::NONE,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
            hash: zobrist::castling(CastlingRights::NONE),
        }
    }

    pub fn side_to_move(&self) -> Color {
        self.side_to_move
    }

    pub fn castling(&self) -> CastlingRights {
        self.castling
    }

    pub fn en_passant(&self) -> Option<Square> {
        self.en_passant
    }

    pub fn halfmove_clock(&self) -> u16 {
        self.halfmove_clock
    }

    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.squares[square.index()]
    }

    pub fn pieces(&self, color: Color, piece_type: PieceType) -> Bitboard {
        self.by_color[color.index()] & self.by_type[piece_type.index()]
    }

    pub fn by_type(&self, piece_type: PieceType) -> Bitboard {
        self.by_type[piece_type.index()]
    }

    pub fn by_color(&self, color: Color) -> Bitboard {
        self.by_color[color.index()]
    }

    pub fn occupied(&self) -> Bitboard {
        self.by_color[0] | self.by_color[1]
    }

    pub fn king_square(&self, color: Color) -> Square {
        self.pieces(color, PieceType::King)
            .first()
            .expect("Both sides have a king.")
    }

    pub fn is_in_check(&self) -> bool {
        self.is_king_attacked(self.side_to_move)
    }

    fn is_king_attacked(&self, color: Color) -> bool {
        !self
            .attackers(self.king_square(color), !color, self.occupied())
            .is_empty()
    }

    /// The pieces of `color` that attack a square, given which squares are occupied.
    pub fn attackers(&self, square: Square, color: Color, occupied: Bitboard) -> Bitboard {
        use PieceType::*;
        let diagonal = self.by_type(Bishop) | self.by_type(Queen);
        let straight = self.by_type(Rook) | self.by_type(Queen);

        // Attacks are symmetric, so look from the square itself. Except for pawns, those need to
        // look in the opposite direction.
        let attackers = (attacks::pawn(!color, square) & self.by_type(Pawn))
            | (attacks::knight(square) & self.by_type(Knight))
            | (attacks::king(square) & self.by_type(King))
            | (attacks::bishop(square, occupied) & diagonal)
            | (attacks::rook(square, occupied) & straight);
        attackers & self.by_color(color)
    }

    /// Plays a move, which has to come from the move generator.
    pub fn make_move(&mut self, m: Move) -> Undo {
        let us = self.side_to_move;
        let (from, to) = (m.from(), m.to());
        let mut undo = Undo {
            captured: None,
            castling: self.castling,
            en_passant: self.en_passant,
            halfmove_clock: self.halfmove_clock,
            hash: self.hash,
        };

        self.set_en_passant(None);
        if m.is_capture() {
            undo.captured = Some(self.remove_piece(capture_square(m, us)));
        }

        let piece = self.remove_piece(from);
        let placed_type = m.promotion().unwrap_or(piece.piece_type);
        self.put_piece(Piece::new(us, placed_type), to);

        if let Some(side) = castle_side(m) {
            let squares = CastleSquares::new(us, side);
            let rook = self.remove_piece(squares.rook_from);
            self.put_piece(rook, squares.rook_to);
        }

        self.hash ^= zobrist::castling(self.castling);
        self.castling.update(from, to);
        self.hash ^= zobrist::castling(self.castling);

        if m.kind() == MoveKind::DoublePush {
            self.set_en_passant(from.forward(us));
        }

        if piece.piece_type == PieceType::Pawn || m.is_capture() {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock += 1;
        }
        if us == Color::Black {
            self.fullmove_number += 1;
        }
        self.side_to_move = !us;
        self.hash ^= zobrist::black_to_move();

        undo
    }

    /// Takes back the last move.
    pub fn unmake_move(&mut self, m: Move, undo: Undo) {
        self.side_to_move = !self.side_to_move;
        let us = self.side_to_move;
        if us == Color::Black {
            self.fullmove_number -= 1;
        }

        if let Some(side) = castle_side(m) {
            let squares = CastleSquares::new(us, side);
            let rook = self.remove_piece(squares.rook_to);
            self.put_piece(rook, squares.rook_from);
        }

        let mut piece = self.remove_piece(m.to());
        if m.promotion().is_some() {
            piece.piece_type = PieceType::Pawn;
        }
        self.put_piece(piece, m.from());

        if let Some(captured) = undo.captured {
            self.put_piece(captured, capture_square(m, us));
        }

        self.castling = undo.castling;
        self.en_passant = undo.en_passant;
        self.halfmove_clock = undo.halfmove_clock;
        self.hash = undo.hash;
    }

    fn put_piece(&mut self, piece: Piece, square: Square) {
        debug_assert!(self.piece_at(square).is_none(), "{square} is occupied.");
        self.toggle_piece(piece, square);
        self.squares[square.index()] = Some(piece);
    }

    fn remove_piece(&mut self, square: Square) -> Piece {
        let piece = self.squares[square.index()]
            .take()
            .expect("There should be a piece to remove.");
        self.toggle_piece(piece, square);
        piece
    }

    fn toggle_piece(&mut self, piece: Piece, square: Square) {
        self.by_type[piece.piece_type.index()] ^= square.into();
        self.by_color[piece.color.index()] ^= square.into();
        self.hash ^= zobrist::piece(piece, square);
    }

    /// Ignores the square if there is no pawn that can use it. Otherwise the same position could
    /// have two different hashes, and we would miss repetitions.
    fn set_en_passant(&mut self, square: Option<Square>) {
        if let Some(old) = self.en_passant {
            self.hash ^= zobrist::en_passant(old);
        }
        self.en_passant = square.filter(|s| {
            let is_white_capturing = s.rank() == 5;
            let capturing = if is_white_capturing {
                Color::White
            } else {
                Color::Black
            };
            let pawns = self.pieces(capturing, PieceType::Pawn);
            !(attacks::pawn(!capturing, *s) & pawns).is_empty()
        });
        if let Some(new) = self.en_passant {
            self.hash ^= zobrist::en_passant(new);
        }
    }

    /// Neither side has enough pieces left to deliver mate.
    pub fn is_insufficient_material(&self) -> bool {
        use PieceType::*;
        let can_mate = self.by_type(Pawn) | self.by_type(Rook) | self.by_type(Queen);
        let minor_pieces = self.by_type(Knight) | self.by_type(Bishop);
        can_mate.is_empty() && minor_pieces.count() <= 1
    }
}

/// Where the captured piece is, which is only different from the destination for en-passant.
fn capture_square(m: Move, us: Color) -> Square {
    if m.kind() == MoveKind::EnPassant {
        m.to()
            .forward(!us)
            .expect("En-passant is never on an edge.")
    } else {
        m.to()
    }
}

fn castle_side(m: Move) -> Option<CastleSide> {
    match m.kind() {
        MoveKind::CastleShort => Some(CastleSide::Short),
        MoveKind::CastleLong => Some(CastleSide::Long),
        _ => None,
    }
}

/// Draws the board, for in the terminal.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const FILES: &str = "    A   B   C   D   E   F   G   H";
        const LINE: &str = "  |---|---|---|---|---|---|---|---|";
        writeln!(f, "{FILES}\n{LINE}")?;
        for rank in (0..8).rev() {
            write!(f, "{} |", rank + 1)?;
            for file in 0..8 {
                let piece = self.piece_at(Square::from_file_rank(file, rank));
                write!(f, " {} |", piece.map_or(' ', Piece::to_char))?;
            }
            writeln!(f, " {}\n{LINE}", rank + 1)?;
        }
        write!(f, "{FILES}")
    }
}
