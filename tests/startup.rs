use std::process::Command;

#[test]
fn missing_token_is_reported() {
    let output = Command::new(env!("CARGO_BIN_EXE_chess_engine"))
        .env_remove("LICHESS_BOT_API_TOKEN")
        .output()
        .expect("The bot should start.");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "Exited successfully.");
    assert!(stderr.contains("LICHESS_BOT_API_TOKEN"), "stderr: {stderr}");
}
