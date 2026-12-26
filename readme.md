# What is this

This is a chess engine! I enjoy chess, and wanted to learn rust. I figured a good way to learn was to write an engine!

This chess engine uses magic bitboards, alpha-beta pruning, zobrist hashes, a transposition table, iterative deepening, quiescence search, and more. It interacts with the Lichess Bot API; so the engine can be played against on their site with their UI. It also works with other chess programs, and in the terminal.

Huge shout out to [The Chess Programming Wiki](https://www.chessprogramming.org/Main_Page), for ideas and approaches to problems encountered when building the engine. I also had help from [Chess Programming's YouTube Channel](https://www.youtube.com/@chessprogramming591); especially for some of the magic bitboard stuff. That part is a bit over my head.

Also big shout out to [Sebastian Lague's YouTube channel](https://www.youtube.com/@SebastianLague) for inspiring me to make this. He makes great videos.

# How to run

## On Lichess

1. Clone this repo.
1. Create a new Lichess Account, and upgrade it to a bot account. Details can be found [here](https://lichess.org/api#tag/Bot/operation/apiBotOnline), and make sure you save your auth token.
1. Add your bot's token as an environment variable named `LICHESS_BOT_API_TOKEN`.
1. Update `config.toml` with the usernames that may challenge your bot.
1. Run `cargo run --release` in the directory for this repo.
1. The bot should be up and running, now you may issue a challenge to it. Then you can play against it!

## In a chess program

The engine supports UCI, so it works with programs like Cute Chess, Arena and En Croissant. Build it with `cargo build --release`, then add `target/release/chess_engine` as an engine with `uci` as its argument.

## In the terminal

`cargo run --release -- play`, or `play black` to let the engine start.

# How it works

| Module                 | What it does                                                   |
| ---------------------- | -------------------------------------------------------------- |
| `types`, `bitboard`    | Colors, pieces, squares, and sets of squares                   |
| `board`                | The position, playing and taking back moves, FEN and hashing   |
| `moves`, `movegen`     | Compact moves, and finding the ones that are legal             |
| `eval`                 | Judging a position without looking ahead                       |
| `search`               | Finding the best move, within a time limit                     |
| `game`                 | A game in progress, and how it ends                            |
| `lichess`, `uci`, `play` | The different ways to play against the engine                |

# Development

-   `cargo test --release` runs the tests. Add `-- --include-ignored` for the slow ones.
-   `cargo run --release -- bench` measures the search. Fewer nodes means better pruning, more nodes per second means faster code.
-   `cargo run --release --example match_engines -- "old.exe uci" "new.exe uci" 200 50 4` plays 200 games between two versions, with 50ms per move and 4 games at the same time. This is the best way to find out if a change made the engine stronger.
-   `cargo run --release --example find_magics` generates new magic numbers.

# Future improvements

-   Opening weakness. Skilled players can get an advantage out of the opening. Add an opening book?
-   Look at pawn structure, king safety and mobility in the evaluation.
-   Skip more useless work in the search, with null move pruning and late move reductions.
-   Think during the opponent's turn.
