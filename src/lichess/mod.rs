//! A bot that plays on [Lichess](https://lichess.org), using the
//! [Bot API](https://lichess.org/api#tag/Bot).

mod client;
mod config;
mod events;
mod player;

pub use client::LICHESS_URL;
pub use config::Config;

use client::{Client, Error};
use events::{Account, AccountEvent, Challenge};
use player::Player;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Connects to Lichess, then accepts challenges and plays games until something is wrong that
/// waiting will not solve.
pub async fn run(base_url: &str, token: &str, config: Config) -> Result<(), String> {
    let client = Client::new(base_url, token);
    let account = client.account().await.map_err(|e| e.to_string())?;
    println!("Connected as {}.", account.username);

    let bot = Bot {
        client,
        account,
        config,
        active_games: Arc::default(),
    };
    let mut backoff = Backoff::default();
    loop {
        match bot.handle_events(&mut backoff).await {
            Ok(()) => println!("The connection was closed."),
            Err(e) if e.is_temporary() => println!("Lost the connection, {e}."),
            Err(e) => return Err(e.to_string()),
        }
        backoff.wait().await;
    }
}

struct Bot {
    client: Client,
    account: Account,
    config: Config,
    /// Lichess announces all ongoing games again when we reconnect.
    active_games: Arc<Mutex<HashSet<String>>>,
}

impl Bot {
    /// Returns when the connection is closed.
    async fn handle_events(&self, backoff: &mut Backoff) -> Result<(), Error> {
        let mut events = self.client.account_events().await?;
        println!("Waiting for challenges.");
        while let Some(event) = events.next().await? {
            backoff.reset();
            match event {
                AccountEvent::Challenge { challenge } => self.handle_challenge(&challenge).await,
                AccountEvent::GameStart { game } => self.start_game(game.id),
                AccountEvent::Other => (),
            }
        }
        Ok(())
    }

    async fn handle_challenge(&self, challenge: &Challenge) {
        let challenger = challenge
            .challenger
            .as_ref()
            .and_then(|player| player.id.as_deref())
            .unwrap_or("anonymous");
        if challenger == self.account.id {
            return;
        }
        if !self.config.is_allowed(challenger) {
            println!("Ignoring {challenger}, who is not on the list of challengers.");
            return;
        }
        // We do not know the rules of the other variants.
        let variant = challenge.variant.key.as_str();
        if !matches!(variant, "standard" | "fromPosition") {
            println!("Ignoring a challenge from {challenger} for {variant}.");
            return;
        }

        match self.client.accept_challenge(&challenge.id).await {
            Ok(()) => println!("Accepted a challenge from {challenger}."),
            Err(e) => println!("Unable to accept a challenge from {challenger}, {e}."),
        }
    }

    /// Plays the game in the background.
    fn start_game(&self, id: String) {
        let is_new = self.active_games.lock().unwrap().insert(id.clone());
        if !is_new {
            return;
        }

        println!("[{id}] The game starts.");
        let player = Player::new(
            self.client.clone(),
            self.account.id.clone(),
            id.clone(),
            self.config.max_time_per_move(),
        );
        let active_games = self.active_games.clone();
        tokio::spawn(async move {
            // In a task of its own, so that a bug in one game does not leave it marked as active.
            let _ = tokio::spawn(player.run()).await;
            active_games.lock().unwrap().remove(&id);
        });
    }
}

/// Waits longer after each failure, to not overload Lichess when something is wrong.
struct Backoff {
    next: Duration,
}

impl Backoff {
    const FIRST: Duration = Duration::from_secs(1);
    /// Lichess asks to wait for a minute when there are too many requests.
    const MAX: Duration = Duration::from_secs(60);

    async fn wait(&mut self) {
        tokio::time::sleep(self.next).await;
        self.next = (self.next * 2).min(Self::MAX);
    }

    fn reset(&mut self) {
        self.next = Self::FIRST;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Backoff { next: Self::FIRST }
    }
}
