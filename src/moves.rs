//! Moves, packed into 16 bits.

use crate::types::{PieceType, Square};
use std::fmt;
use std::num::NonZeroU16;
use std::ops::{Deref, DerefMut};

/// What is special about a move. Bit 2 is set for captures, and bit 3 for promotions.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum MoveKind {
    Quiet = 0,
    DoublePush = 1,
    CastleShort = 2,
    CastleLong = 3,
    Capture = 4,
    EnPassant = 5,
    PromoteKnight = 8,
    PromoteBishop = 9,
    PromoteRook = 10,
    PromoteQueen = 11,
    CapturePromoteKnight = 12,
    CapturePromoteBishop = 13,
    CapturePromoteRook = 14,
    CapturePromoteQueen = 15,
}

impl MoveKind {
    fn from_bits(bits: u16) -> Self {
        match bits {
            0 => MoveKind::Quiet,
            1 => MoveKind::DoublePush,
            2 => MoveKind::CastleShort,
            3 => MoveKind::CastleLong,
            4 => MoveKind::Capture,
            5 => MoveKind::EnPassant,
            8 => MoveKind::PromoteKnight,
            9 => MoveKind::PromoteBishop,
            10 => MoveKind::PromoteRook,
            11 => MoveKind::PromoteQueen,
            12 => MoveKind::CapturePromoteKnight,
            13 => MoveKind::CapturePromoteBishop,
            14 => MoveKind::CapturePromoteRook,
            15 => MoveKind::CapturePromoteQueen,
            _ => unreachable!("Moves are only created from a valid kind."),
        }
    }
}

/// Bits 0-5 are the origin, 6-11 the destination, and 12-15 the kind.
///
/// Never zero, because the origin and destination differ. So `Option<Move>` is 16 bits as well.
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Move(NonZeroU16);

impl Move {
    pub fn new(from: Square, to: Square, kind: MoveKind) -> Self {
        let bits = from.index() as u16 | (to.index() as u16) << 6 | (kind as u16) << 12;
        Move(NonZeroU16::new(bits).expect("A move has to go somewhere."))
    }

    pub fn from(self) -> Square {
        Square::new((self.0.get() & 63) as usize)
    }

    pub fn to(self) -> Square {
        Square::new((self.0.get() >> 6 & 63) as usize)
    }

    pub fn kind(self) -> MoveKind {
        MoveKind::from_bits(self.0.get() >> 12)
    }

    pub fn is_capture(self) -> bool {
        self.0.get() & (4 << 12) != 0
    }

    pub fn is_castle(self) -> bool {
        matches!(self.kind(), MoveKind::CastleShort | MoveKind::CastleLong)
    }

    pub fn promotion(self) -> Option<PieceType> {
        match self.kind() {
            MoveKind::PromoteKnight | MoveKind::CapturePromoteKnight => Some(PieceType::Knight),
            MoveKind::PromoteBishop | MoveKind::CapturePromoteBishop => Some(PieceType::Bishop),
            MoveKind::PromoteRook | MoveKind::CapturePromoteRook => Some(PieceType::Rook),
            MoveKind::PromoteQueen | MoveKind::CapturePromoteQueen => Some(PieceType::Queen),
            _ => None,
        }
    }
}

/// UCI notation, like `e2e4` or `e7e8q`.
impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", self.from(), self.to())?;
        if let Some(piece_type) = self.promotion() {
            write!(f, "{}", piece_type.to_char())?;
        }
        Ok(())
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self} ({:?})", self.kind())
    }
}

/// More than the number of moves in any legal position, which is 218.
const MAX_MOVES: usize = 256;

/// A list of moves that lives on the stack, since allocating one for every position is slow.
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    pub fn new() -> Self {
        let placeholder = Move::new(Square::A8, Square::H1, MoveKind::Quiet);
        MoveList {
            moves: [placeholder; MAX_MOVES],
            len: 0,
        }
    }

    pub fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }

    pub fn retain(&mut self, mut keep: impl FnMut(Move) -> bool) {
        let mut kept = 0;
        for i in 0..self.len {
            if keep(self.moves[i]) {
                self.moves[kept] = self.moves[i];
                kept += 1;
            }
        }
        self.len = kept;
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for MoveList {
    type Target = [Move];

    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl DerefMut for MoveList {
    fn deref_mut(&mut self) -> &mut [Move] {
        &mut self.moves[..self.len]
    }
}
