//! Lets the bot play against a small imitation of Lichess, on this computer.

use chess_engine::game::Game;
use chess_engine::lichess::{self, Config};
use chess_engine::movegen::legal_moves;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;

/// After this many moves of the bot the connection drops, and later the opponent resigns.
const MOVES_BEFORE_DROP: usize = 2;
const MOVES_BEFORE_RESIGNATION: usize = 5;

struct Server {
    state: Mutex<State>,
    /// Lines for the game stream, an empty one means that the connection has to be closed.
    game_lines: broadcast::Sender<String>,
    account_lines: broadcast::Sender<String>,
}

#[derive(Default)]
struct State {
    game: Game,
    moves: Vec<String>,
    bot_moves: usize,
    is_over: bool,
    accepted: Vec<String>,
    chats: usize,
    game_streams: usize,
    rejected_moves: Vec<String>,
}

impl State {
    fn json(&self) -> String {
        let status = if self.is_over { "resign" } else { "started" };
        format!(
            r#"{{"type":"gameState","moves":"{}","wtime":3000,"btime":3000,"winc":0,"binc":0,"status":"{status}"}}"#,
            self.moves.join(" ")
        )
    }

    fn play(&mut self, m: &str) -> bool {
        let is_legal = self.game.play_text(m);
        if is_legal {
            self.moves.push(m.to_string());
        }
        is_legal
    }
}

impl Server {
    async fn start() -> (Arc<Self>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = Arc::new(Server {
            state: Mutex::default(),
            game_lines: broadcast::channel(100).0,
            account_lines: broadcast::channel(100).0,
        });
        let accepting = server.clone();
        tokio::spawn(async move {
            while let Ok((connection, _)) = listener.accept().await {
                tokio::spawn(accepting.clone().handle(connection));
            }
        });
        (server, url)
    }

    async fn handle(self: Arc<Self>, mut connection: TcpStream) {
        let mut request = Vec::new();
        while !request.windows(4).any(|w| w == b"\r\n\r\n") {
            match connection.read_buf(&mut request).await {
                Ok(0) | Err(_) => return,
                Ok(_) => (),
            }
        }
        let request = String::from_utf8_lossy(&request).to_string();
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer secret"));
        let path = request.split(' ').nth(1).unwrap();
        let parts: Vec<&str> = path.split('/').skip(2).collect();

        match parts[..] {
            ["account"] => answer(&mut connection, 200, r#"{"id":"bot","username":"Bot"}"#).await,
            ["stream", "event"] => {
                let lines = self.account_lines.subscribe();
                let challenge = |id, name, variant| {
                    format!(
                        r#"{{"type":"challenge","challenge":{{"id":"{id}","challenger":{{"id":"{name}","name":"x"}},"variant":{{"key":"{variant}"}}}}}}"#
                    )
                };
                let first = [
                    r#"{"type":"somethingNew","x":1}"#.to_string(),
                    "this is not json".to_string(),
                    challenge("stranger-game", "stranger", "standard"),
                    challenge("variant-game", "friend", "atomic"),
                    challenge("good-game", "friend", "standard"),
                ];
                stream(connection, first.to_vec(), lines).await;
            }
            ["challenge", id, "accept"] => {
                self.state.lock().unwrap().accepted.push(id.to_string());
                // Twice, like after a reconnect.
                let start = r#"{"type":"gameStart","game":{"id":"good-game","color":"white"}}"#;
                self.account_lines
                    .send(format!("{start}\n{start}"))
                    .unwrap();
                answer(&mut connection, 200, "{}").await;
            }
            ["bot", "game", "stream", "good-game"] => {
                let (first, lines) = {
                    let mut state = self.state.lock().unwrap();
                    state.game_streams += 1;
                    let full = format!(
                        r#"{{"type":"gameFull","id":"good-game","white":{{"id":"bot"}},"black":{{"aiLevel":1}},"initialFen":"startpos","state":{}}}"#,
                        state.json()
                    );
                    (full, self.game_lines.subscribe())
                };
                stream(connection, vec![first], lines).await;
            }
            ["bot", "game", "good-game", "move", m] => {
                let is_accepted = self.receive_move(m);
                let status = if is_accepted { 200 } else { 400 };
                answer(&mut connection, status, "{}").await;
            }
            ["bot", "game", "good-game", "chat"] => {
                self.state.lock().unwrap().chats += 1;
                answer(&mut connection, 200, "{}").await;
            }
            _ => panic!("Unexpected request: {path}"),
        }
    }

    fn receive_move(&self, m: &str) -> bool {
        let mut state = self.state.lock().unwrap();
        // The bot plays white.
        if state.moves.len() % 2 != 0 || !state.play(m) {
            state.rejected_moves.push(m.to_string());
            return false;
        }
        state.bot_moves += 1;
        let mut lines = vec![state.json()];

        if state.bot_moves == MOVES_BEFORE_RESIGNATION {
            state.is_over = true;
            lines.push(state.json());
        } else {
            let reply = legal_moves(state.game.position())[0].to_string();
            state.play(&reply);
            let chat = r#"{"type":"chatLine","username":"friend","text":"debug","room":"player"}"#;
            // The same state twice, that happens for draw offers.
            lines.extend([state.json(), chat.to_string(), state.json()]);
        }
        if state.bot_moves == MOVES_BEFORE_DROP {
            lines = vec![String::new()];
        }
        for line in lines {
            let _ = self.game_lines.send(line);
        }
        true
    }
}

async fn answer(connection: &mut TcpStream, status: u16, body: &str) {
    let length = body.len();
    let response = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
    );
    let _ = connection.write_all(response.as_bytes()).await;
}

/// Sends lines until the connection has to close, cut into pieces in inconvenient places.
async fn stream(
    mut connection: TcpStream,
    first: Vec<String>,
    mut lines: broadcast::Receiver<String>,
) {
    let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
    connection.write_all(head.as_bytes()).await.unwrap();
    let mut text = format!("\n{}\n\n", first.join("\n"));
    loop {
        for piece in text.as_bytes().chunks(70) {
            let mut chunk = format!("{:x}\r\n", piece.len()).into_bytes();
            chunk.extend_from_slice(piece);
            chunk.extend_from_slice(b"\r\n");
            if connection.write_all(&chunk).await.is_err() {
                return;
            }
            connection.flush().await.unwrap();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        match lines.recv().await {
            Ok(line) if !line.is_empty() => text = format!("{line}\n"),
            _ => return,
        }
    }
}

fn config() -> Config {
    Config::parse("challengers = ['Friend']\nmax_seconds_per_move = 0.05").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn plays_a_game_despite_a_bad_connection() {
    let (server, url) = Server::start().await;
    let bot = tokio::spawn(async move { lichess::run(&url, "secret", config()).await });

    let is_over = async {
        while !server.state.lock().unwrap().is_over {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(20), is_over).await;
    // Leave some time for unwanted extra moves.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!bot.is_finished(), "The bot should wait for the next game.");
    bot.abort();

    let state = server.state.lock().unwrap();
    assert!(result.is_ok(), "Stuck after: {:?}", state.moves);
    assert_eq!(state.accepted, ["good-game"]);
    assert_eq!(state.bot_moves, MOVES_BEFORE_RESIGNATION);
    assert_eq!(state.rejected_moves, [""; 0]);
    assert_eq!(state.game_streams, 2, "Connects once more after the drop.");
    assert!(state.chats > 0);
}

#[tokio::test]
async fn a_refused_token_is_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        let _ = connection.read(&mut [0; 4096]).await;
        answer(&mut connection, 401, "{}").await;
    });
    let error = lichess::run(&url, "wrong", config()).await.unwrap_err();
    assert_eq!(error, "Lichess refused the token");
}

#[test]
fn a_missing_token_is_reported() {
    let output = Command::new(env!("CARGO_BIN_EXE_chess_engine"))
        .env_remove("LICHESS_BOT_API_TOKEN")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("LICHESS_BOT_API_TOKEN"), "stderr: {stderr}");
}
