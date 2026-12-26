//! Sending requests to Lichess, and reading its streams.

use super::events::{Account, AccountEvent, GameEvent};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use std::fmt;
use std::marker::PhantomData;
use std::time::Duration;

pub const LICHESS_URL: &str = "https://lichess.org";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Lichess sends something every few seconds, so the connection is lost if we hear nothing.
const STREAM_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub enum Error {
    Connection(reqwest::Error),
    /// Lichess answered, but not with what we asked for.
    Refused(StatusCode, String),
    /// A stream went silent.
    Silent,
}

impl Error {
    /// Whether the same request could work later. If not, then something is wrong with it.
    pub fn is_temporary(&self) -> bool {
        match self {
            Error::Connection(_) | Error::Silent => true,
            Error::Refused(status, _) => {
                status.is_server_error() || *status == StatusCode::TOO_MANY_REQUESTS
            }
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Connection(e) => write!(f, "unable to reach Lichess: {e}"),
            Error::Refused(StatusCode::UNAUTHORIZED, _) => write!(f, "Lichess refused the token"),
            Error::Refused(status, body) => write!(f, "Lichess answered {status}: {body}"),
            Error::Silent => write!(f, "the connection went silent"),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Error::Connection(e)
    }
}

/// Cheap to clone, all clones use the same connections.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    token: String,
}

impl Client {
    pub fn new(base_url: &str, token: &str) -> Self {
        Client {
            http: reqwest::Client::new(),
            base_url: base_url.to_string(),
            token: token.to_string(),
        }
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response, Error> {
        let response = request.bearer_auth(&self.token).send().await?;
        let status = response.status();
        if status.is_success() {
            Ok(response)
        } else {
            let body = response.text().await.unwrap_or_default();
            Err(Error::Refused(status, body))
        }
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<(), Error> {
        let request = self.http.post(format!("{}{path}", self.base_url));
        self.send(request.form(form).timeout(REQUEST_TIMEOUT))
            .await?;
        Ok(())
    }

    async fn stream<T>(&self, path: &str) -> Result<Stream<T>, Error> {
        let request = self.http.get(format!("{}{path}", self.base_url));
        // The timeout of a request includes reading the whole answer, so that does not work here.
        let response = tokio::time::timeout(STREAM_TIMEOUT, self.send(request))
            .await
            .map_err(|_| Error::Silent)??;
        Ok(Stream {
            response,
            lines: LineBuffer::default(),
            messages: PhantomData,
        })
    }

    pub async fn account(&self) -> Result<Account, Error> {
        let request = self.http.get(format!("{}/api/account", self.base_url));
        let response = self.send(request.timeout(REQUEST_TIMEOUT)).await?;
        Ok(response.json().await?)
    }

    pub async fn account_events(&self) -> Result<Stream<AccountEvent>, Error> {
        self.stream("/api/stream/event").await
    }

    pub async fn game_events(&self, game_id: &str) -> Result<Stream<GameEvent>, Error> {
        self.stream(&format!("/api/bot/game/stream/{game_id}"))
            .await
    }

    pub async fn accept_challenge(&self, challenge_id: &str) -> Result<(), Error> {
        self.post(&format!("/api/challenge/{challenge_id}/accept"), &[])
            .await
    }

    pub async fn make_move(&self, game_id: &str, m: &str) -> Result<(), Error> {
        self.post(&format!("/api/bot/game/{game_id}/move/{m}"), &[])
            .await
    }

    pub async fn send_chat(&self, game_id: &str, room: &str, text: &str) -> Result<(), Error> {
        let form = [("room", room), ("text", text)];
        self.post(&format!("/api/bot/game/{game_id}/chat"), &form)
            .await
    }
}

/// A connection that stays open, on which Lichess sends one JSON message per line.
pub struct Stream<T> {
    response: Response,
    lines: LineBuffer,
    messages: PhantomData<T>,
}

impl<T: DeserializeOwned> Stream<T> {
    /// Waits for the next message, `None` means that Lichess closed the connection.
    pub async fn next(&mut self) -> Result<Option<T>, Error> {
        loop {
            while let Some(line) = self.lines.next_line() {
                match serde_json::from_slice(&line) {
                    Ok(message) => return Ok(Some(message)),
                    Err(e) => println!(
                        "Skipping a message that we do not understand ({e}): {}",
                        String::from_utf8_lossy(&line)
                    ),
                }
            }
            let chunk = tokio::time::timeout(STREAM_TIMEOUT, self.response.chunk())
                .await
                .map_err(|_| Error::Silent)??;
            match chunk {
                Some(bytes) => self.lines.add(&bytes),
                None => return Ok(None),
            }
        }
    }
}

/// Puts lines back together, since the network can split or combine them in any way.
#[derive(Default)]
struct LineBuffer {
    bytes: Vec<u8>,
}

impl LineBuffer {
    fn add(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Takes out the next complete line. Skips empty ones, those only keep the connection alive.
    fn next_line(&mut self) -> Option<Vec<u8>> {
        loop {
            let end = self.bytes.iter().position(|byte| *byte == b'\n')?;
            let line: Vec<u8> = self.bytes.drain(..=end).collect();
            let line = line.trim_ascii();
            if !line.is_empty() {
                return Some(line.to_vec());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_survive_any_split() {
        let text = "\n{\"a\":\"\u{e9}\"}\n\n\r\n{\"b\":2}\n{\"unfinished\"";
        for size in 1..text.len() {
            let mut buffer = LineBuffer::default();
            let mut lines = Vec::new();
            for chunk in text.as_bytes().chunks(size) {
                buffer.add(chunk);
                while let Some(line) = buffer.next_line() {
                    lines.push(String::from_utf8(line).unwrap());
                }
            }
            assert_eq!(
                lines,
                ["{\"a\":\"\u{e9}\"}", "{\"b\":2}"],
                "chunks of {size}"
            );
        }
    }

    #[test]
    fn only_some_errors_are_temporary() {
        let refused = |status| Error::Refused(status, String::new());
        assert!(refused(StatusCode::TOO_MANY_REQUESTS).is_temporary());
        assert!(refused(StatusCode::BAD_GATEWAY).is_temporary());
        assert!(!refused(StatusCode::UNAUTHORIZED).is_temporary());
        assert!(!refused(StatusCode::NOT_FOUND).is_temporary());
    }
}
