use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn usage_command(home: &Path, action: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_herdr-usage"));
    command.arg(action).env("HOME", home).env("CODEX_HOME", home.join("codex"));
    command
}

fn collect(home: &Path) -> Value {
    let output = usage_command(home, "collect").output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    serde_json::from_slice(&output.stdout).unwrap()
}

fn report_claude(home: &Path, duration: u64, used: f64) {
    let mut child = usage_command(home, "claude-statusline")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = json!({
        "session_id": "claude-session",
        "cost": {"total_api_duration_ms": duration},
        "rate_limits": {"five_hour": {"used_percentage": used, "resets_at": 1_800_000_000}}
    });
    child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn reads_both_providers_and_ignores_an_idle_claude_update() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path();
    assert_eq!(collect(path), json!({"claude": null, "codex": null}));

    report_claude(path, 10, 24.5);
    report_claude(path, 10, 99.0);

    let sessions = path.join("codex/sessions/2026/12/29");
    fs::create_dir_all(&sessions).unwrap();
    let event = json!({
        "timestamp": "2026-12-29T00:00:00.250Z",
        "payload": {"rate_limits": {
            "limit_id": "codex",
            "primary": {"window_minutes": 300, "used_percent": 10.5, "resets_at": 1_800_000_000},
            "secondary": {"window_minutes": 10080, "used_percent": 45, "resets_at": 1_800_500_000}
        }}
    });
    let unrelated_event = json!({
        "timestamp": "2026-12-29T00:01:00Z",
        "payload": {"rate_limits": {"limit_id": "another-provider"}}
    });
    fs::write(sessions.join("session.jsonl"), format!("{event}\n{unrelated_event}\n{{")).unwrap();

    let usage = collect(path);
    assert_eq!(usage["claude"]["h"]["used"], json!(24.5));
    assert!(usage["claude"]["w"].is_null());
    assert_eq!(usage["codex"]["h"], json!({"used": 10.5, "reset": 1_800_000_000}));
    assert_eq!(usage["codex"]["w"]["used"].as_f64(), Some(45.0));
    assert_eq!(usage["codex"]["seen"], json!(1_798_502_400));
}
