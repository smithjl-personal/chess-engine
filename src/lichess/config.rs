use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The players that may challenge the bot.
    pub challengers: Vec<String>,
    max_seconds_per_move: f64,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let describe = |e: &dyn std::fmt::Display| format!("Unable to use {}: {e}", path.display());
        let text = std::fs::read_to_string(path).map_err(|e| describe(&e))?;
        Self::parse(&text).map_err(|e| describe(&e))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        Duration::try_from_secs_f64(config.max_seconds_per_move)
            .map_err(|e| format!("invalid max_seconds_per_move: {e}"))?;
        Ok(config)
    }

    pub fn max_time_per_move(&self) -> Duration {
        Duration::from_secs_f64(self.max_seconds_per_move)
    }

    /// Usernames on Lichess are not case-sensitive.
    pub fn is_allowed(&self, username: &str) -> bool {
        self.challengers
            .iter()
            .any(|name| name.eq_ignore_ascii_case(username))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_included_config_is_valid() {
        Config::parse(include_str!("../../config.toml")).unwrap();
    }

    #[test]
    fn mistakes_are_errors() {
        assert!(Config::parse("challengers = []").is_err());
        assert!(Config::parse("challengers = []\nmax_seconds_per_move = -1.0").is_err());
        assert!(Config::parse("challenger = []\nmax_seconds_per_move = 1.0").is_err());
    }

    #[test]
    fn usernames_ignore_case() {
        let config = Config::parse("challengers = ['Alice']\nmax_seconds_per_move = 1.0").unwrap();
        assert!(config.is_allowed("alice"));
        assert!(!config.is_allowed("bob"));
    }
}
