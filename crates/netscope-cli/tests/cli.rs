#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use assert_cmd::Command;
use tempfile::TempDir;

fn command() -> Command {
    Command::cargo_bin("netscope").unwrap()
}

fn write_config(dir: &TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("netscope.toml");
    std::fs::write(&path, body).unwrap();
    path
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn config_validate_default_exit_0() {
    let dir = tempfile::tempdir().unwrap();

    command()
        .current_dir(dir.path())
        .args(["config", "validate"])
        .assert()
        .success()
        .stdout(predicates::str::contains("configuração válida"));
}

#[test]
fn invalid_config_exit_2_and_stderr_names_field() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(&dir, "[test]\nduration = \"10s\"\nwarmup = \"6s\"\n");

    command()
        .args(["--config", path.to_str().unwrap(), "config", "validate"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("test.warmup"));
}

#[test]
fn config_show_roundtrips() {
    let dir = tempfile::tempdir().unwrap();

    let output = command()
        .current_dir(dir.path())
        .args(["config", "show"])
        .output()
        .unwrap();
    assert!(output.status.success());

    let text = stdout_of(&output);
    let value: toml::Value = toml::from_str(&text).unwrap();
    assert_eq!(value["server"]["preset"].as_str(), Some("cloudflare"));

    let protocols: Vec<&str> = value["bench"]["protocols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|protocol| protocol.as_str().unwrap())
        .collect();
    let expected = if cfg!(feature = "http2") {
        vec!["http1", "http2"]
    } else {
        vec!["http1"]
    };
    assert_eq!(protocols, expected);

    netscope_core::config::Config::from_toml(&text).unwrap();
}

#[test]
fn config_show_uses_config_flag() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(
        &dir,
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n",
    );

    let output = command()
        .args(["--config", path.to_str().unwrap(), "config", "show"])
        .output()
        .unwrap();
    assert!(output.status.success());

    let text = stdout_of(&output);
    assert!(text.contains("preset = \"custom\""));
    assert!(text.contains("example.com"));
}

#[test]
fn completion_bash_and_powershell() {
    for shell in ["bash", "powershell"] {
        let output = command().args(["completion", shell]).output().unwrap();
        assert!(output.status.success(), "{shell}");
        assert!(stdout_of(&output).contains("netscope"), "{shell}");
    }
}

#[cfg(not(feature = "quic"))]
#[test]
fn http3_without_quic_exit_2() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(&dir, "[test]\nprotocol = \"http3\"\n");

    command()
        .args(["--config", path.to_str().unwrap(), "config", "validate"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("test.protocol"));
}

#[cfg(not(feature = "http2"))]
#[test]
fn http2_without_feature_exit_2() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_config(&dir, "[test]\nprotocol = \"http2\"\n");

    command()
        .args(["--config", path.to_str().unwrap(), "config", "validate"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("test.protocol"));
}
