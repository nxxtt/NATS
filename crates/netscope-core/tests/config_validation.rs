#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use netscope_core::config::target::{HostPort, parse_host_port};
use netscope_core::config::{Config, ConfigError, FieldError, Preset, ServerConfig};
use netscope_core::report::WarningCode;
use netscope_core::units::ByteCount;

fn parse(toml: &str) -> Config {
    Config::from_toml(toml).unwrap()
}

fn error_list(toml: &str) -> Vec<FieldError> {
    match Config::from_toml(toml).unwrap_err() {
        ConfigError::Invalid { errors } => errors,
        other => panic!("erro inesperado: {other}"),
    }
}

fn fields(toml: &str) -> Vec<String> {
    error_list(toml)
        .into_iter()
        .map(|error| error.field)
        .collect()
}

fn assert_field(toml: &str, field: &str) {
    let fields = fields(toml);
    assert!(fields.iter().any(|item| item == field), "{fields:?}");
}

#[test]
fn warmup_above_half_duration_is_invalid() {
    let errors = error_list("[test]\nduration = \"10s\"\nwarmup = \"6s\"\n");
    let error = errors
        .iter()
        .find(|error| error.field == "test.warmup")
        .unwrap();

    assert!(error.reason.contains("6s"), "{}", error.reason);
    assert!(error.reason.contains("5s"), "{}", error.reason);
    assert!(
        error.reason.contains("test.duration / 2"),
        "{}",
        error.reason
    );
}

#[test]
fn warmup_error_in_bytes_mode_mentions_safety_cap() {
    let errors = error_list("[test]\nmode = \"bytes\"\nduration = \"10s\"\nwarmup = \"6s\"\n");
    let error = errors
        .iter()
        .find(|error| error.field == "test.warmup")
        .unwrap();

    assert!(
        error.reason.contains("teto de segurança"),
        "{}",
        error.reason
    );
}

#[test]
fn warmup_zero_is_valid() {
    let config = parse("[test]\nwarmup = \"0s\"\n");

    assert_eq!(config.test.warmup, Duration::ZERO);
}

#[test]
fn sample_interval_range() {
    assert_field(
        "[test]\nsample_interval = \"99ms\"\n",
        "test.sample_interval",
    );
    assert_field(
        "[test]\nsample_interval = \"1001ms\"\n",
        "test.sample_interval",
    );
    let config = parse("[test]\nsample_interval = \"100ms\"\n");
    assert_eq!(config.test.sample_interval, Duration::from_millis(100));
}

#[test]
fn request_bytes_range() {
    assert_field("[test]\nrequest_bytes = \"999KB\"\n", "test.request_bytes");
    assert_field("[test]\nrequest_bytes = \"1001MB\"\n", "test.request_bytes");
    let config = parse("[test]\nrequest_bytes = \"1MB\"\n");
    assert_eq!(config.test.request_bytes, ByteCount::new(1_000_000));
}

#[test]
fn duration_and_streams_ranges() {
    assert_field("[test]\nduration = \"500ms\"\n", "test.duration");
    assert_field("[test]\nduration = \"301s\"\n", "test.duration");
    assert_field("[test]\nstreams = 0\n", "test.streams");
    assert_field("[test]\nstreams = 65\n", "test.streams");

    let config = parse("[test]\nduration = \"1s\"\nwarmup = \"0s\"\nstreams = 1\n");
    assert_eq!(config.test.duration, Duration::from_secs(1));
    assert_eq!(config.test.streams, 1);
}

#[test]
fn duration_mode_ignores_byte_targets() {
    let config = parse(
        "[test]\n\
         mode = \"duration\"\n\
         download_bytes = \"0\"\n\
         upload_bytes = \"0\"\n",
    );

    assert_eq!(config.test.download_bytes, ByteCount::new(0));
    assert_eq!(config.test.upload_bytes, ByteCount::new(0));
}

#[test]
fn bytes_target_above_cap_is_invalid() {
    assert_field(
        "[test]\nmode = \"bytes\"\ndownload_bytes = \"300MB\"\n",
        "test.download_bytes",
    );
    assert_field(
        "[test]\nmode = \"bytes\"\nupload_bytes = \"150MB\"\n",
        "test.upload_bytes",
    );
}

#[test]
fn bytes_target_zero_is_invalid() {
    assert_field(
        "[test]\nmode = \"bytes\"\ndownload_bytes = \"0\"\n",
        "test.download_bytes",
    );
}

#[test]
fn cloudflare_cap_above_limit_is_invalid() {
    assert_field(
        "[test]\nmax_download_bytes = \"3GB\"\n",
        "test.max_download_bytes",
    );
    assert_field(
        "[test]\nmax_upload_bytes = \"2GB\"\n",
        "test.max_upload_bytes",
    );
}

#[test]
fn host_and_scheme_must_match() {
    assert_field(
        "[server]\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://other.com/up\"\n",
        "server.upload_url",
    );
    assert_field(
        "[server]\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"http://example.com/up\"\n",
        "server.upload_url",
    );
}

#[test]
fn urls_must_be_http_or_https_and_credential_free() {
    assert_field(
        "[server]\n\
         download_url = \"ftp://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n",
        "server.download_url",
    );
    assert_field(
        "[server]\n\
         download_url = \"https://user:pass@example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n",
        "server.download_url",
    );
}

#[test]
fn sni_derived_only_for_https_hostname() {
    assert_eq!(
        parse("").server.effective_sni().as_deref(),
        Some("speed.cloudflare.com")
    );

    let https = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n",
    );
    assert_eq!(https.server.effective_sni().as_deref(), Some("example.com"));

    let http = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"http://example.com/down\"\n\
         upload_url = \"http://example.com/up\"\n",
    );
    assert_eq!(http.server.effective_sni(), None);

    let ip = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://1.2.3.4/down\"\n\
         upload_url = \"https://1.2.3.4/up\"\n",
    );
    assert_eq!(ip.server.effective_sni(), None);
}

#[test]
fn explicit_sni_with_http_is_invalid() {
    assert_field(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"http://example.com/down\"\n\
         upload_url = \"http://example.com/up\"\n\
         sni = \"example.com\"\n",
        "server.sni",
    );
}

#[test]
fn explicit_sni_with_ip_is_invalid() {
    assert_field(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://1.2.3.4/down\"\n\
         upload_url = \"https://1.2.3.4/up\"\n\
         sni = \"example.com\"\n",
        "server.sni",
    );
}

#[test]
fn effective_sni_returns_none_for_explicit_sni_with_ip() {
    let server = ServerConfig {
        preset: Preset::Custom,
        download_url: "https://1.2.3.4/down".to_owned(),
        upload_url: "https://1.2.3.4/up".to_owned(),
        latency_target: "auto".to_owned(),
        dns_server: None,
        sni: Some("example.com".to_owned()),
    };

    assert_eq!(server.effective_sni(), None);
}

#[test]
fn explicit_sni_must_be_a_hostname() {
    assert_field(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n\
         sni = \"1.2.3.4\"\n",
        "server.sni",
    );
    assert_field(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n\
         sni = \"example.com:443\"\n",
        "server.sni",
    );
}

#[test]
fn sni_mismatch_warning() {
    let config = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n\
         sni = \"other.example.com\"\n",
    );

    assert!(
        config
            .warnings()
            .iter()
            .any(|warning| matches!(warning.code, WarningCode::SniMismatch))
    );
    assert!(matches!(parse("").warnings().as_slice(), []));
}

#[test]
fn latency_target_auto_and_port_inheritance() {
    let default = parse("");
    let target = default.effective_latency_target().unwrap();
    assert_eq!(target.host, "speed.cloudflare.com");
    assert_eq!(target.port, Some(443));

    let inherited = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com:8443/down\"\n\
         upload_url = \"https://example.com:8443/up\"\n\
         latency_target = \"latency.example.com\"\n",
    );
    let target = inherited.effective_latency_target().unwrap();
    assert_eq!(target.host, "latency.example.com");
    assert_eq!(target.port, Some(8443));

    let explicit = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com/down\"\n\
         upload_url = \"https://example.com/up\"\n\
         latency_target = \"latency.example.com:9443\"\n",
    );
    assert_eq!(
        explicit.effective_latency_target().unwrap().port,
        Some(9443)
    );

    assert_field(
        "[server]\nlatency_target = \"https://example.com\"\n",
        "server.latency_target",
    );
}

#[test]
fn tcp_target_inherits_port() {
    let config = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com:8443/down\"\n\
         upload_url = \"https://example.com:8443/up\"\n\
         [diagnostics]\n\
         tcp_target = \"probe.example.com\"\n",
    );
    let target = config.effective_tcp_target().unwrap();
    assert_eq!(target.host, "probe.example.com");
    assert_eq!(target.port, Some(8443));

    let default = parse(
        "[server]\n\
         preset = \"custom\"\n\
         download_url = \"https://example.com:8443/down\"\n\
         upload_url = \"https://example.com:8443/up\"\n",
    );
    let target = default.effective_tcp_target().unwrap();
    assert_eq!(target.host, "example.com");
    assert_eq!(target.port, Some(8443));

    assert_field(
        "[diagnostics]\ntcp_target = \"probe.example.com/path\"\n",
        "diagnostics.tcp_target",
    );
}

#[test]
fn udp_target_requires_port() {
    assert_field(
        "[diagnostics]\n\
         udp = true\n\
         udp_target = \"udp.example.com\"\n",
        "diagnostics.udp_target",
    );

    let config = parse(
        "[diagnostics]\n\
         udp = true\n\
         udp_target = \"udp.example.com:9000\"\n",
    );
    assert_eq!(config.effective_udp_target().unwrap().port, Some(9000));
}

#[test]
fn dns_server_defaults_to_53() {
    let config = parse("[server]\ndns_server = \"1.1.1.1\"\n");
    assert_eq!(config.effective_dns_server().unwrap().port, Some(53));

    let config = parse("[server]\ndns_server = \"1.1.1.1:5353\"\n");
    assert_eq!(config.effective_dns_server().unwrap().port, Some(5353));

    assert_field(
        "[server]\ndns_server = \"1.1.1.1:0\"\n",
        "server.dns_server",
    );
}

#[test]
fn host_port_parser() {
    assert_eq!(
        parse_host_port("[::1]:443").unwrap(),
        HostPort {
            host: "::1".to_owned(),
            port: Some(443),
        }
    );
    assert_eq!(parse_host_port("[2001:db8::1]").unwrap().port, None);
    assert_eq!(parse_host_port("example.com").unwrap().host, "example.com");
    assert_eq!(parse_host_port("example.com:443").unwrap().port, Some(443));
    assert!(parse_host_port("example.com:0").is_err());
    assert!(parse_host_port("example.com:65536").is_err());
    assert!(parse_host_port("https://example.com").is_err());
    assert!(parse_host_port("example.com/path").is_err());
    assert!(parse_host_port("user@example.com").is_err());
    assert!(parse_host_port("::1").is_err());
    assert!(parse_host_port("").is_err());
}
