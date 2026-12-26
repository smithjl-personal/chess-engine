//! Scores are in centipawns, for the side to move. Mates are special: they are close to [`MATE`],
//! and one lower for each ply it takes, so that faster mates are better.

pub type Score = i32;

pub const DRAW: Score = 0;
pub const MATE: Score = 30_000;
/// Higher than any score.
pub const INFINITY: Score = 32_000;

/// The deepest that a search can go, in plies.
pub const MAX_PLY: usize = 128;
const MATE_THRESHOLD: Score = MATE - 2 * MAX_PLY as Score;

/// The side to move is mated, this many plies from the root.
pub const fn mated_in(ply: usize) -> Score {
    ply as Score - MATE
}

/// The number of plies until mate. Negative if the side to move gets mated.
pub fn plies_to_mate(score: Score) -> Option<i32> {
    if score > MATE_THRESHOLD {
        Some(MATE - score)
    } else if score < -MATE_THRESHOLD {
        Some(-MATE - score)
    } else {
        None
    }
}

// The same position can be reached at different plies. So the transposition table stores mates as
// the distance from that position, instead of from the root.
pub(super) fn to_table(score: Score, ply: usize) -> i16 {
    let relative = match plies_to_mate(score) {
        Some(_) => score + score.signum() * ply as Score,
        None => score,
    };
    relative as i16
}

pub(super) fn from_table(stored: i16, ply: usize) -> Score {
    let score = stored as Score;
    match plies_to_mate(score) {
        Some(_) => score - score.signum() * ply as Score,
        None => score,
    }
}
