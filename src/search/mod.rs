//! Finding the best move, with an iteratively deepening alpha-beta search.
//!
//! This uses the "negamax" form: every score is from the point of view of the side to move, so a
//! score for the opponent only needs to be negated.

mod limits;
mod ordering;
mod score;
mod table;

pub use limits::{Clock, Limits};
pub use score::{plies_to_mate, Score, DRAW, INFINITY, MATE, MAX_PLY};

use crate::board::Position;
use crate::eval::evaluate;
use crate::game::Game;
use crate::movegen::{has_legal_move, is_legal, legal_moves, pseudo_legal_moves, MoveFilter};
use crate::moves::Move;
use limits::Timer;
use ordering::{is_tactical, MovePicker, QuietHistory};
use score::mated_in;
use std::time::{Duration, Instant};
use table::{Bound, TranspositionTable};

pub const DEFAULT_HASH_MEGABYTES: usize = 64;

/// Looking at the clock takes a while, so only do it once per this many positions.
const NODES_PER_TIME_CHECK: u64 = 1024;

/// The outcome of a search, also reported after each completed depth.
#[derive(Clone, Debug)]
pub struct SearchResult {
    /// `None` if there are no legal moves.
    pub best_move: Option<Move>,
    pub score: Score,
    /// The last depth that was completed.
    pub depth: u8,
    pub nodes: u64,
    pub time: Duration,
}

impl SearchResult {
    pub fn nodes_per_second(&self) -> u64 {
        (self.nodes as f64 / self.time.as_secs_f64().max(1e-6)) as u64
    }
}

/// Holds everything that is worth keeping between the moves of a game.
pub struct Searcher {
    table: TranspositionTable,
    history: QuietHistory,
    /// The hashes of all positions before the current one, including the ones in the game.
    path: Vec<u64>,
    timer: Timer,
    nodes: u64,
    /// The best move so far at the current depth.
    root_best: Option<(Move, Score)>,
}

impl Searcher {
    pub fn new(hash_megabytes: usize) -> Self {
        Searcher {
            table: TranspositionTable::new(hash_megabytes),
            history: QuietHistory::new(),
            path: Vec::new(),
            timer: Timer::start(&Limits::default()),
            nodes: 0,
            root_best: None,
        }
    }

    /// Forgets everything, for when a new game starts.
    pub fn clear(&mut self) {
        self.table.clear();
        self.history = QuietHistory::new();
    }

    /// The moves that both sides are expected to play, starting with the given move.
    pub fn expected_line(&self, position: &Position, first: Move, depth: u8) -> Vec<Move> {
        let mut position = position.clone();
        let mut line = vec![first];
        position.make_move(first);
        while line.len() < depth as usize {
            // The entry could be of another position with the same hash, so check the move.
            let next = self
                .table
                .get(position.hash())
                .and_then(|entry| entry.best_move)
                .filter(|m| legal_moves(&position).contains(m));
            let Some(m) = next else { break };
            line.push(m);
            position.make_move(m);
        }
        line
    }

    /// How full the transposition table is, in thousandths.
    pub fn hash_permille(&self) -> usize {
        self.table.permille_used()
    }

    /// Searches deeper and deeper until a limit is reached. There is always a best move if there
    /// are legal moves, even without any time.
    pub fn search(
        &mut self,
        game: &Game,
        limits: &Limits,
        mut on_depth: impl FnMut(&Self, &SearchResult),
    ) -> SearchResult {
        let start = Instant::now();
        self.timer = Timer::start(limits);
        self.nodes = 0;
        self.path = game.history().to_vec();
        self.table.start_new_search();
        self.history.start_new_search();

        let mut position = game.position().clone();
        let mut result = SearchResult {
            best_move: legal_moves(&position).first().copied(),
            score: DRAW,
            depth: 0,
            nodes: 0,
            time: Duration::ZERO,
        };
        if result.best_move.is_none() {
            result.score = no_moves_score(&position, 0);
            return result;
        }

        let max_depth = limits.depth.unwrap_or(MAX_PLY as u8 / 2);
        for depth in 1..=max_depth {
            self.root_best = None;
            self.negamax(&mut position, depth, 0, -INFINITY, INFINITY);

            // Even an unfinished depth is useful, because it starts with the previous best move.
            if let Some((best_move, score)) = self.root_best {
                result.best_move = Some(best_move);
                result.score = score;
            }
            result.nodes = self.nodes;
            result.time = start.elapsed();
            if self.timer.is_stopped() {
                break;
            }
            result.depth = depth;
            on_depth(self, &result);

            // Searching deeper cannot improve a mate that is within the depth we already searched.
            if plies_to_mate(result.score).is_some_and(|plies| plies.abs() <= depth as i32) {
                break;
            }
        }
        result
    }

    /// Returns the score of the position. If it is outside of the window between `alpha` and
    /// `beta`, then it is only a bound.
    fn negamax(
        &mut self,
        position: &mut Position,
        depth: u8,
        ply: usize,
        mut alpha: Score,
        beta: Score,
    ) -> Score {
        if ply > 0 && self.is_draw(position) {
            return DRAW;
        }
        if depth == 0 {
            return self.quiescence(position, ply, alpha, beta);
        }

        self.count_node();
        if self.timer.is_stopped() {
            return DRAW;
        }

        let hash = position.hash();
        let entry = self.table.get(hash);
        if let Some(entry) = entry.filter(|_| ply > 0) {
            if entry.is_decisive(depth, ply, alpha, beta) {
                return entry.score(ply);
            }
        }

        let original_alpha = alpha;
        let mut best_score = -INFINITY;
        let mut best_move = None;
        let moves = pseudo_legal_moves(position, MoveFilter::All);
        let table_move = entry.and_then(|entry| entry.best_move);
        for m in MovePicker::new(position, moves, table_move, &self.history, ply) {
            if !is_legal(position, m) {
                continue;
            }

            let undo = position.make_move(m);
            self.path.push(hash);
            let score = -self.negamax(position, depth - 1, ply + 1, -beta, -alpha);
            self.path.pop();
            position.unmake_move(m, undo);
            if self.timer.is_stopped() {
                return DRAW;
            }

            if score > best_score {
                best_score = score;
                best_move = Some(m);
                if ply == 0 {
                    self.root_best = Some((m, score));
                }
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                if !is_tactical(m) {
                    self.history.add_success(position, m, depth, ply);
                }
                break;
            }
        }
        if best_move.is_none() {
            return no_moves_score(position, ply);
        }

        let bound = if best_score <= original_alpha {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        self.table
            .store(hash, ply, depth, best_score, bound, best_move);
        best_score
    }

    /// Continues the search with only captures and queen promotions, until the position is quiet.
    /// Otherwise we could stop right after winning a pawn, and not see that it costs a queen.
    fn quiescence(
        &mut self,
        position: &mut Position,
        ply: usize,
        mut alpha: Score,
        beta: Score,
    ) -> Score {
        self.count_node();
        if self.timer.is_stopped() {
            return DRAW;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(position);
        }

        // Nobody is forced to capture, so the current evaluation is the least we can get. But that
        // is not true in check, so then look at every way out.
        let is_in_check = position.is_in_check();
        let mut best_score = -INFINITY;
        let mut filter = MoveFilter::All;
        if !is_in_check {
            best_score = evaluate(position);
            alpha = alpha.max(best_score);
            if alpha >= beta {
                return best_score;
            }
            filter = MoveFilter::Tactical;
        }

        let moves = pseudo_legal_moves(position, filter);
        for m in MovePicker::new(position, moves, None, &self.history, ply) {
            if !is_legal(position, m) {
                continue;
            }

            let undo = position.make_move(m);
            let score = -self.quiescence(position, ply + 1, -beta, -alpha);
            position.unmake_move(m, undo);
            if self.timer.is_stopped() {
                return DRAW;
            }

            best_score = best_score.max(score);
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }

        if best_score == -INFINITY {
            // In check without any legal moves.
            return mated_in(ply);
        }
        best_score
    }

    /// One repetition is enough to call it a draw. If going back to an earlier position is the best
    /// that both sides can do, then they can do that again.
    fn is_draw(&self, position: &Position) -> bool {
        // Captures and pawn moves can never be undone, so there is no need to look further back.
        // It takes at least 4 plies to repeat a position.
        let clock = position.halfmove_clock() as usize;
        let is_repetition = (4..=clock.min(self.path.len()))
            .step_by(2)
            .any(|plies| self.path[self.path.len() - plies] == position.hash());

        // Mate on the last move takes precedence over the 50-move rule.
        let is_fifty_moves = clock >= 100 && (!position.is_in_check() || has_legal_move(position));

        is_repetition || is_fifty_moves || position.is_insufficient_material()
    }

    fn count_node(&mut self) {
        self.nodes += 1;
        if self.nodes % NODES_PER_TIME_CHECK == 0 {
            self.timer.update();
        }
    }
}

/// The score when there are no legal moves.
fn no_moves_score(position: &Position, ply: usize) -> Score {
    if position.is_in_check() {
        mated_in(ply)
    } else {
        DRAW
    }
}

#[cfg(test)]
mod tests;
