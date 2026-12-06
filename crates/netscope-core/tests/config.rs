#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use netscope_core::config::{Config, ConfigError, Preset};
use netscope_core::phase::TestMode;
use netscope_core::units::ByteCount;

const CLOUDFLARE_DOWN: &str = "https://speed.cloudflare.com/__down?bytes={bytes}";
const CLOUDFLARE_UP: &str = "https://speed.cloudflare.com/__up";

#[test]
fn default_config_is_valid_cloudflare() {
    let config = Config::from_toml("").unwrap();

    assert_eq!(config.general.timeout, Duration::from_secs(5));
    assert_eq!(config.general.log_level, "info");
    assert_eq!(config.server.preset, Preset::Cloudflare);
    assert_eq!(config.server.download_url, CLOUDFLARE_DOWN);
    assert_eq!(config.server.upload_url, CLOUDFLARE_UP);
    assert_eq!(config.server.latency_target, "auto");
    assert_eq!(config.test.mode, TestMode::Duration);
    assert_eq!(config.test.streams, 4);
    assert_eq!(config.test.duration, Duration::from_secs(10));
    assert_eq!(config.test.warmup, Duration::from_secs(1));
    assert_eq!(config.test.request_bytes, ByteCount::new(25_000_000));
    assert_eq!(config.test.sample_interval, Duration::from_millis(100));
    assert_eq!(
        config.test.max_download_bytes,
        Some(ByteCount::new(200_000_000))
    );
    assert_eq!(
        config.test.max_upload_bytes,
        Some(ByteCount::new(100_000_000))
    );
    assert!(config.diagnostics.dns);
    assert!(!config.diagnostics.pcap);
    assert_eq!(
        config.monitor.probe_bytes,
        Some(ByteCount::new(100_000_000))
    );
    assert_eq!(config.monitor.latency_samples, 30);
    assert_eq!(config.bench.runs, 10);
    assert_eq!(config.bench.streams, vec![1, 2, 4, 8]);
}

#[test]
fn unknown_field_is_rejected() {
    let err = Config::from_toml("[test]\nstrms = 4\n").unwrap_err();

    assert!(matches!(err, ConfigError::Parse { .. }), "{err}");
    assert!(err.to_string().contains("strms"), "{err}");
}

#[test]
fn explicit_file_missing_reports_path() {
    let dir = tempfile::tempdir().unwrap();
    let expected = dir.path().join("missing.toml");

    let err = Config::from_file(&expected).unwrap_err();

    match &err {
        ConfigError::Io { path, .. } => assert_eq!(path, &expected),
        other => panic!("erro inesperado: {other}"),
    }
    assert!(err.to_string().contains("missing.toml"), "{err}");
}

#[test]
fn custom_preset_requires_both_urls() {
    let err = Config::from_toml("[server]\npreset = \"custom\"\n").unwrap_err();

    let ConfigError::Invalid { errors } = err else {
        panic!("erro inesperado: {err}");
    };
    assert!(
        errors.iter().any(|e| e.field == "server.download_url"),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.field == "server.upload_url"),
        "{errors:?}"
    );
}

#[test]
fn explicit_urls_override_cloudflare_preset() {
    let config = Config::from_toml(
        "[server]\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n",
    )
    .unwrap();

    assert_eq!(config.server.preset, Preset::Cloudflare);
    assert_eq!(config.server.download_url, "https://example.com/down");
    assert_eq!(config.server.upload_url, "https://example.com/up");
    assert_eq!(config.test.max_download_bytes, None);
    assert_eq!(config.test.max_upload_bytes, None);
}

#[test]
fn explicit_caps_override_default() {
    let config = Config::from_toml(
        "[test]\n\
         max_download_bytes = \"300MB\"\n\
         max_upload_bytes = \"50MB\"\n",
    )
    .unwrap();

    assert_eq!(
        config.test.max_download_bytes,
        Some(ByteCount::new(300_000_000))
    );
    assert_eq!(
        config.test.max_upload_bytes,
        Some(ByteCount::new(50_000_000))
    );
}

#[test]
fn config_show_roundtrips() {
    let config = Config::from_toml("").unwrap();

    let text = toml::to_string_pretty(&config).unwrap();
    for section in [
        "[general]",
        "[server]",
        "[test]",
        "[diagnostics]",
        "[monitor]",
        "[bench]",
    ] {
        assert!(text.contains(section), "seção {section} ausente:\n{text}");
    }

    let reparsed = Config::from_toml(&text).unwrap();
    assert_eq!(config, reparsed);
}
