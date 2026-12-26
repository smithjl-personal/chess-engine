# Making the engine stronger

Ideas in the order that I would do them, from the most strength for the least work. Written in December 2026, after the redesign.

| #   | Change                           | Expected gain           | Work   | Main files                     |
| --- | -------------------------------- | ----------------------- | ------ | ------------------------------ |
| 1   | Use the clock wisely             | +104 Elo for 2x time \* | Small  | `limits.rs`, `search/mod.rs`   |
| 2   | Null-move pruning                | +60 Elo \*              | Small  | `search/mod.rs`, `board/mod.rs` |
| 3   | Late move reductions             | +72 Elo on top of #2 \* | Small  | `search/mod.rs`                |
| 4   | Skip losing captures             | Medium                  | Medium | `movegen`, `ordering.rs`       |
| 5   | Better evaluation                | Large, in small steps   | Medium | `eval.rs`                      |
| 6   | Tune the evaluation              | Medium to large         | Large  | `eval.rs`, a new example       |
| 7   | Opening book                     | Small, but more variety | Medium | A new module                   |
| 8   | Think during the opponent's turn | Medium in long games    | Medium | `lichess/player.rs`            |

\* Measured with a quick prototype, in 200 games at 20ms per move. The margin of error is about 45 Elo either way, and gains are usually smaller with more time per move. The other rows are estimates.

## What a real game showed

[The first game on Lichess after the redesign](https://lichess.org/game/IeJOT0m2) was a win in 25 moves with 5+3 minutes. Still, it shows what to work on:

- **The clock was barely used.** The bot finished with 4:26 of its 5:00 left, because it never used more than 5 seconds per move. The maximum is 15 seconds now, see #1 for what else can be done.
- **It moved the queen three times in the first six moves** (`Qxd5`, `Qe6+`, `Qf5`), instead of getting other pieces out. The evaluation only knows how good each square is, so it does not see that as a problem. See #5 and #7.
- **It only looked 7 or 8 plies ahead** in 2 seconds. The prototype of #2 and #3 reached 13 or 14 in the same time. See #2 and #3.

## The changes

### 1. Use the clock wisely

`Clock::time_for_move` suggests 1/30 of the remaining time plus half of the increment, up to `max_seconds_per_move` in `config.toml`. That is 11.5 seconds at the start of a 5+3 game. Every move gets its full time, whether it is a hard decision or not.

- Do not start another depth when most of the time is gone, since it will probably not finish.
- Think longer when the best move keeps changing, and shorter when there is only one legal move.

### 2. Null-move pruning

Pretend to skip our turn. If the opponent still cannot do anything about our advantage, then a real move will surely be good enough as well, so stop looking. The search after the skipped turn can be a few plies less deep, which makes it cheap.

- Skip it in check, and right after another skipped turn.
- Skip it with only a king and pawns. There, having to move can be a disadvantage (zugzwang), which breaks the reasoning.
- `Position` needs a way to pass the turn. That has to update the hash and clear the en-passant square.

### 3. Late move reductions

With good move ordering, the best move is nearly always one of the first few. So search the later, quiet moves less deep. If one of them turns out to be better than expected, search it again at full depth.

- Combine this with principal variation search: after the first move, only ask "is this one better?" with a window of a single point. That is a lot cheaper than finding the exact score.
- Do not reduce captures, promotions, or moves that give check or get out of check.

### 4. Skip losing captures

Quiescence search looks at every capture, even a queen taking a protected pawn. Static exchange evaluation (SEE) plays out all captures on one square, to find out who gains material. Use it to skip losing captures in the quiescence search, and to try them last in the normal search.

### 5. Better evaluation

Right now it only knows the value of each piece, and which squares are good. Add these one at a time, and test each one:

1. **Passed pawns**, worth more the further they are. The most important for endgames.
2. **Mobility**: the number of squares a piece can go to. This also rewards getting pieces out early.
3. **King safety**: pawns in front of the king, and enemy pieces aiming at the squares around it.
4. **Pawn structure**: penalties for doubled and isolated pawns.
5. **Small bonuses**: two bishops, and rooks on open files.

`king_score` already moves between middlegame and endgame values. The other terms will need that too.

### 6. Tune the evaluation

All values are guesses. Texel tuning takes a large set of positions with known results, and adjusts the values until the evaluation predicts those results best. Do this after #5, because there is not much to tune yet. A small neural network (NNUE) is what the strongest engines use instead, but that is a project of its own.

### 7. Opening book

Lichess offers its [opening explorer](https://lichess.org/api#tag/Opening-Explorer) through an API, or use a book file in the Polyglot format. Picking a random move from the popular ones also makes games more varied.

### 8. Think during the opponent's turn

Also called pondering. Guess the opponent's move, and search the position after it. If the guess was right, we got that time for free. Even if it was wrong, the transposition table has useful entries.

## How to test a change

1. Build the current version and keep a copy of the program, as `old.exe` for example.
2. Make one change, then run `cargo test --release`. The perft tests are only about the rules, so also add a test for the change itself.
3. Run `cargo run --release -- bench` before and after. This shows if there are fewer nodes, or more nodes per second.
4. Play a match. 200 games can only show large differences, so use 1,000 or more for small ones. Keep the change if the whole confidence interval is above zero.

```sh
cargo run --release --example match_engines -- "target/release/chess_engine uci" "old.exe uci" 1000 50 4
```

Fewer nodes is not always better: a change can also skip moves that mattered. Only a match shows whether the engine got stronger.
