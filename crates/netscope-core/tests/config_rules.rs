#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use netscope_core::config::{
    BenchProtocol, ColorChoice, Config, ConfigError, IpFamily, OutputFormat, Preset,
    ProtocolFeatures, default_bench_protocols, validate_protocol_features,
};
use netscope_core::units::{ByteCount, ProtocolSelection};

fn parse(toml: &str) -> Config {
    Config::from_toml(toml).unwrap()
}

fn fields(toml: &str) -> Vec<String> {
    match Config::from_toml(toml).unwrap_err() {
        ConfigError::Invalid { errors } => errors.into_iter().map(|error| error.field).collect(),
        other => panic!("erro inesperado: {other}"),
    }
}

fn assert_field(toml: &str, field: &str) {
    let fields = fields(toml);
    assert!(fields.iter().any(|item| item == field), "{fields:?}");
}

#[test]
fn udp_requires_udp_target() {
    assert_field("[diagnostics]\nudp = true\n", "diagnostics.udp_target");

    let disabled = parse("[diagnostics]\nudp_target = \"udp.example.com:9000\"\n");
    assert!(!disabled.diagnostics.udp);

    let enabled = parse("[diagnostics]\nudp = true\nudp_target = \"udp.example.com:9000\"\n");
    assert!(enabled.diagnostics.udp);
}

#[test]
fn probe_bytes_tristate() {
    assert_eq!(
        parse("").monitor.probe_bytes,
        Some(ByteCount::new(100_000_000))
    );
    assert_eq!(
        parse("[monitor]\nprobe_bytes = \"none\"\n")
            .monitor
            .probe_bytes,
        None
    );
    assert_eq!(
        parse("[monitor]\nprobe_bytes = \"unlimited\"\n")
            .monitor
            .probe_bytes,
        None
    );
    assert_eq!(
        parse("[monitor]\nprobe_bytes = \"50MB\"\n")
            .monitor
            .probe_bytes,
        Some(ByteCount::new(50_000_000))
    );
    assert_field("[monitor]\nprobe_bytes = \"0\"\n", "monitor.probe_bytes");
}

#[test]
fn monitor_ranges() {
    assert_field(
        "[monitor]\nprobe_duration = \"500ms\"\n",
        "monitor.probe_duration",
    );
    assert_field(
        "[monitor]\nprobe_duration = \"61s\"\n",
        "monitor.probe_duration",
    );
    assert_field(
        "[monitor]\nlatency_samples = 9\n",
        "monitor.latency_samples",
    );
    assert_field("[monitor]\ninterval = \"0s\"\n", "monitor.interval");

    let config = parse(
        "[monitor]\n\
         interval = \"1s\"\n\
         probe_duration = \"60s\"\n\
         latency_samples = 10\n\
         count = 0\n",
    );
    assert_eq!(config.monitor.interval, Duration::from_secs(1));
    assert_eq!(config.monitor.probe_duration, Duration::from_secs(60));
    assert_eq!(config.monitor.latency_samples, 10);
}

#[test]
fn sample_interval_not_above_probe_duration() {
    let config = parse(
        "[test]\n\
         sample_interval = \"1s\"\n\
         [monitor]\n\
         probe_duration = \"1s\"\n",
    );
    assert_eq!(config.test.sample_interval, Duration::from_secs(1));

    let fields = fields(
        "[test]\n\
         sample_interval = \"1s\"\n\
         [monitor]\n\
         probe_duration = \"500ms\"\n",
    );
    assert!(fields.iter().any(|item| item == "test.sample_interval"));
    assert!(fields.iter().any(|item| item == "monitor.probe_duration"));
}

#[test]
fn bench_streams_doubling_chain() {
    assert_eq!(parse("").bench.streams, vec![1, 2, 4, 8]);
    assert_eq!(parse("[bench]\nstreams = [1]\n").bench.streams, vec![1]);
    assert_eq!(
        parse("[bench]\nstreams = [2, 4, 8, 16, 32, 64]\n")
            .bench
            .streams,
        vec![2, 4, 8, 16, 32, 64]
    );

    for invalid in [
        "[]",
        "[0, 1]",
        "[1, 3]",
        "[4, 2]",
        "[1, 1]",
        "[1, 2, 4, 8, 16, 32, 64, 128]",
    ] {
        assert_field(&format!("[bench]\nstreams = {invalid}\n"), "bench.streams");
    }
}

#[test]
fn bench_protocols_non_empty_unique() {
    assert_field("[bench]\nprotocols = []\n", "bench.protocols");
    assert_field(
        "[bench]\nprotocols = [\"http1\", \"http1\"]\n",
        "bench.protocols",
    );

    let config = parse("[bench]\nprotocols = [\"http1\", \"http2\", \"http3\"]\n");
    assert_eq!(
        config.bench.protocols,
        vec![
            BenchProtocol::Http1,
            BenchProtocol::Http2,
            BenchProtocol::Http3
        ]
    );
}

#[test]
fn bench_runs_min_one() {
    assert_field("[bench]\nruns = 0\n", "bench.runs");

    assert_eq!(parse("[bench]\nruns = 1\n").bench.runs, 1);
    assert_eq!(parse("[bench]\nruns = 9\n").bench.runs, 9);
}

#[test]
fn ip_family_output_color_log_level_values() {
    let config = parse(
        "[general]\n\
         log_level = \"debug\"\n\
         output = \"json\"\n\
         color = \"never\"\n\
         ip_family = \"ipv6\"\n",
    );
    assert_eq!(config.general.log_level, "debug");
    assert_eq!(config.general.output, OutputFormat::Json);
    assert_eq!(config.general.color, ColorChoice::Never);
    assert_eq!(config.general.ip_family, IpFamily::Ipv6);
    assert_eq!(parse("").server.preset, Preset::Cloudflare);

    assert_field("[general]\nlog_level = \"verbose\"\n", "general.log_level");
    for invalid in [
        "[general]\noutput = \"yaml\"\n",
        "[general]\ncolor = \"rainbow\"\n",
        "[general]\nip_family = \"ipx\"\n",
    ] {
        assert!(matches!(
            Config::from_toml(invalid),
            Err(ConfigError::Parse { .. })
        ));
    }
}

#[test]
fn timeout_positive() {
    assert_field("[general]\ntimeout = \"0s\"\n", "general.timeout");

    assert_eq!(
        parse("[general]\ntimeout = \"250ms\"\n").general.timeout,
        Duration::from_millis(250)
    );
}

#[test]
fn default_bench_protocols_http2_feature() {
    assert_eq!(default_bench_protocols(false), vec![BenchProtocol::Http1]);
    assert_eq!(
        default_bench_protocols(true),
        vec![BenchProtocol::Http1, BenchProtocol::Http2]
    );
}

#[test]
fn protocol_feature_validation() {
    let config = parse(
        "[test]\n\
         protocol = \"http2\"\n\
         [bench]\n\
         protocols = [\"http1\", \"http3\"]\n",
    );

    assert_eq!(config.test.protocol, ProtocolSelection::Http2);
    let errors = validate_protocol_features(
        &config,
        ProtocolFeatures {
            http2: false,
            quic: false,
        },
    );
    assert!(
        errors.iter().any(|error| error.field == "test.protocol"),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|error| error.field == "bench.protocols"),
        "{errors:?}"
    );

    let errors = validate_protocol_features(
        &config,
        ProtocolFeatures {
            http2: true,
            quic: true,
        },
    );
    assert_eq!(errors, Vec::new());
}
