//! The basic building blocks: colors, pieces and squares.

use std::fmt;
use std::ops::Not;
use std::str::FromStr;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub const ALL: [Color; 2] = [Color::White, Color::Black];

    pub const fn index(self) -> usize {
        self as usize
    }
}

impl Not for Color {
    type Output = Color;

    fn not(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceType {
    pub const ALL: [PieceType; 6] = [
        PieceType::Pawn,
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// The lowercase letter, as used in FEN and UCI.
    pub const fn to_char(self) -> char {
        match self {
            PieceType::Pawn => 'p',
            PieceType::Knight => 'n',
            PieceType::Bishop => 'b',
            PieceType::Rook => 'r',
            PieceType::Queen => 'q',
            PieceType::King => 'k',
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub color: Color,
    pub piece_type: PieceType,
}

impl Piece {
    pub const fn new(color: Color, piece_type: PieceType) -> Self {
        Piece { color, piece_type }
    }

    /// The FEN letter, uppercase for white.
    pub fn to_char(self) -> char {
        let letter = self.piece_type.to_char();
        match self.color {
            Color::White => letter.to_ascii_uppercase(),
            Color::Black => letter,
        }
    }

    pub fn from_char(letter: char) -> Option<Self> {
        let color = if letter.is_ascii_uppercase() {
            Color::White
        } else {
            Color::Black
        };
        PieceType::ALL
            .into_iter()
            .find(|piece_type| piece_type.to_char() == letter.to_ascii_lowercase())
            .map(|piece_type| Piece::new(color, piece_type))
    }
}

/// A square on the board. Index 0 is a8, 7 is h8, and 63 is h1; so the board reads like a FEN.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Square(u8);

impl Square {
    pub const A8: Square = Square(0);
    pub const D8: Square = Square(3);
    pub const E8: Square = Square(4);
    pub const F8: Square = Square(5);
    pub const H8: Square = Square(7);
    pub const A1: Square = Square(56);
    pub const D1: Square = Square(59);
    pub const E1: Square = Square(60);
    pub const F1: Square = Square(61);
    pub const H1: Square = Square(63);

    pub const fn new(index: usize) -> Self {
        assert!(index < 64);
        Square(index as u8)
    }

    /// `file` 0 is the a-file, and `rank` 0 is the first rank.
    pub const fn from_file_rank(file: usize, rank: usize) -> Self {
        assert!(file < 8 && rank < 8);
        Square::new((7 - rank) * 8 + file)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn file(self) -> usize {
        self.index() % 8
    }

    pub const fn rank(self) -> usize {
        7 - self.index() / 8
    }

    /// The same square, seen from the other side of the board.
    pub const fn flip(self) -> Self {
        Square(self.0 ^ 56)
    }

    /// One step towards the opponent's side, `None` when that is off the board.
    pub fn forward(self, color: Color) -> Option<Self> {
        let index = match color {
            Color::White => self.0.checked_sub(8)?,
            Color::Black => self.0 + 8,
        };
        (index < 64).then_some(Square(index))
    }

    /// The number of king moves between two squares.
    pub fn distance(self, other: Square) -> usize {
        let files = self.file().abs_diff(other.file());
        let ranks = self.rank().abs_diff(other.rank());
        files.max(ranks)
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let file = (b'a' + self.file() as u8) as char;
        write!(f, "{}{}", file, self.rank() + 1)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseSquareError;

impl fmt::Display for ParseSquareError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "expected a square between a1 and h8")
    }
}

impl std::error::Error for ParseSquareError {}

impl FromStr for Square {
    type Err = ParseSquareError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.as_bytes() {
            [file @ b'a'..=b'h', rank @ b'1'..=b'8'] => Ok(Square::from_file_rank(
                (file - b'a') as usize,
                (rank - b'1') as usize,
            )),
            _ => Err(ParseSquareError),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_round_trip() {
        for index in 0..64 {
            let square = Square::new(index);
            assert_eq!(square.to_string().parse(), Ok(square));
        }
        assert_eq!("e2".parse(), Ok(Square::new(52)));
        assert_eq!("a8".parse(), Ok(Square::A8));
    }

    #[test]
    fn invalid_squares_are_errors() {
        for text in ["", "e", "e22", "a0", "a9", "i1", "77", "  ", "\u{e9}"] {
            assert!(text.parse::<Square>().is_err(), "Parsed `{text}`.");
        }
    }

    #[test]
    fn forward_stops_at_the_edge() {
        assert_eq!(Square::E1.forward(Color::Black), None);
        assert_eq!(Square::E8.forward(Color::White), None);
        assert_eq!(Square::E1.forward(Color::White).unwrap().to_string(), "e2");
    }

    #[test]
    fn pieces_round_trip() {
        for letter in "PNBRQKpnbrqk".chars() {
            assert_eq!(Piece::from_char(letter).unwrap().to_char(), letter);
        }
        assert_eq!(Piece::from_char('x'), None);
    }
}
