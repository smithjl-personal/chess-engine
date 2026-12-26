//! The transposition table: a big cache of positions that were already searched.

use super::score::{self, Score};
use crate::moves::Move;

/// How the stored score relates to the real one. Alpha-beta often only proves that a position is
/// good (or bad) enough to stop looking, without finding out its exact score.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    Exact,
    /// The real score is this, or higher.
    Lower,
    /// The real score is this, or lower.
    Upper,
}

#[derive(Copy, Clone)]
pub struct Entry {
    hash: u64,
    /// The mate scores in here count from this position, instead of from the root.
    score: i16,
    pub best_move: Option<Move>,
    pub depth: u8,
    pub bound: Bound,
    /// The search that stored this entry, to recognize old ones.
    generation: u8,
}

impl Entry {
    pub fn score(&self, ply: usize) -> Score {
        score::from_table(self.score, ply)
    }

    /// Whether the score settles a search with this depth and window.
    pub fn is_decisive(&self, depth: u8, ply: usize, alpha: Score, beta: Score) -> bool {
        self.depth >= depth
            && match self.bound {
                Bound::Exact => true,
                Bound::Lower => self.score(ply) >= beta,
                Bound::Upper => self.score(ply) <= alpha,
            }
    }
}

pub struct TranspositionTable {
    entries: Vec<Option<Entry>>,
    generation: u8,
}

impl TranspositionTable {
    pub fn new(megabytes: usize) -> Self {
        let capacity = megabytes.max(1) * 1024 * 1024 / size_of::<Option<Entry>>();
        // Round down to a power of two, so that the index is simply the lowest bits of the hash.
        let size = 1 << capacity.ilog2();
        TranspositionTable {
            entries: vec![None; size],
            generation: 0,
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(None);
    }

    /// Entries of earlier searches stay useful, but from now on they are replaced first.
    pub fn start_new_search(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    fn index(&self, hash: u64) -> usize {
        hash as usize & (self.entries.len() - 1)
    }

    pub fn get(&self, hash: u64) -> Option<Entry> {
        self.entries[self.index(hash)].filter(|entry| entry.hash == hash)
    }

    pub fn store(
        &mut self,
        hash: u64,
        ply: usize,
        depth: u8,
        score: Score,
        bound: Bound,
        best_move: Option<Move>,
    ) {
        let index = self.index(hash);
        // Keep deep results of other positions, they took a lot more work.
        if let Some(old) = self.entries[index] {
            if old.hash != hash && old.generation == self.generation && old.depth > depth {
                return;
            }
        }
        self.entries[index] = Some(Entry {
            hash,
            score: score::to_table(score, ply),
            best_move,
            depth,
            bound,
            generation: self.generation,
        });
    }

    /// How full the table is with entries of the current search, in thousandths.
    pub fn permille_used(&self) -> usize {
        self.entries
            .iter()
            .take(1000)
            .flatten()
            .filter(|entry| entry.generation == self.generation)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::super::score::MATE;
    use super::*;

    #[test]
    fn entries_are_small() {
        assert_eq!(size_of::<Option<Entry>>(), 16);
    }

    #[test]
    fn bounds_only_settle_the_right_windows() {
        let mut table = TranspositionTable::new(1);
        let mut settles = |bound, alpha, beta| {
            table.store(1, 0, 3, 50, bound, None);
            table.get(1).unwrap().is_decisive(3, 0, alpha, beta)
        };
        assert!(settles(Bound::Exact, 0, 100));
        assert!(!settles(Bound::Lower, 0, 100));
        assert!(settles(Bound::Lower, 0, 50));
        assert!(!settles(Bound::Upper, 0, 100));
        assert!(settles(Bound::Upper, 50, 100));
        assert!(!table.get(1).unwrap().is_decisive(4, 0, 0, 100));
        assert!(table.get(2).is_none());
    }

    #[test]
    fn mates_are_relative_to_the_position() {
        let mut table = TranspositionTable::new(1);
        // Mate 7 plies from the root, found 5 plies deep. So it is 2 plies away.
        table.store(1, 5, 3, MATE - 7, Bound::Exact, None);
        assert_eq!(table.get(1).unwrap().score(0), MATE - 2);
        table.store(1, 5, 3, -(MATE - 7), Bound::Exact, None);
        assert_eq!(table.get(1).unwrap().score(1), -(MATE - 3));
    }

    #[test]
    fn deep_entries_are_kept_until_the_next_search() {
        let mut table = TranspositionTable::new(1);
        let same_slot = 1 + table.entries.len() as u64;
        table.store(1, 0, 9, 0, Bound::Exact, None);
        table.store(same_slot, 0, 2, 0, Bound::Exact, None);
        assert!(table.get(1).is_some());

        table.start_new_search();
        table.store(same_slot, 0, 2, 0, Bound::Exact, None);
        assert!(table.get(same_slot).is_some());
    }
}
