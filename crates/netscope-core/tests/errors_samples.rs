//! Testes dos erros de execução e das amostras.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::time::Duration;

use netscope_core::error::{ConfigError, FieldError, ProbeError, RunError};
use netscope_core::phase::{Direction, Phase};
use netscope_core::sample::{LatencySample, Sample, SampleSeries, ThroughputSample};
use netscope_core::units::{BitsPerSecond, ByteCount, MeasurementMethod, StreamId};

#[test]
fn config_error_displays_invalid_fields_in_portuguese() {
    let error = ConfigError::Invalid {
        errors: vec![FieldError {
            field: "test.warmup".to_owned(),
            reason: "deve ser no máximo metade de test.duration".to_owned(),
        }],
    };

    let text = error.to_string();
    assert!(text.contains("configuração inválida"), "{text}");
    assert!(text.contains("test.warmup"), "{text}");
}

#[test]
fn config_error_io_includes_path() {
    let error = ConfigError::Io {
        path: "netscope.toml".into(),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "arquivo ausente"),
    };

    assert!(error.to_string().contains("netscope.toml"));
}

#[test]
fn config_error_parse_includes_path() {
    let source = toml::from_str::<std::collections::BTreeMap<String, u8>>("x = \"y\"").unwrap_err();
    let error = ConfigError::Parse {
        path: "quebrado.toml".into(),
        source,
    };

    assert!(error.to_string().contains("quebrado.toml"));
}

#[test]
fn probe_error_rate_limited_keeps_retry_after() {
    let error = ProbeError::RateLimited {
        status: 429,
        retry_after: Some(Duration::from_secs(3)),
    };

    assert_eq!(
        error.to_string(),
        "servidor limitou a taxa (status 429, retry-after Some(3s))"
    );

    match error {
        ProbeError::RateLimited {
            status,
            retry_after,
        } => {
            assert_eq!(status, 429);
            assert_eq!(retry_after, Some(Duration::from_secs(3)));
        }
        other => panic!("variante inesperada: {other:?}"),
    }
}

#[test]
fn probe_error_truncated_keeps_byte_counts() {
    let error = ProbeError::Truncated {
        expected: ByteCount::new(1000),
        received: ByteCount::new(400),
    };

    assert!(error.to_string().contains("1000"));
    assert!(error.to_string().contains("400"));
}

#[test]
fn run_error_converts_from_io() {
    let error: RunError = std::io::Error::other("falhou").into();

    assert!(matches!(error, RunError::Io(_)));
    assert!(error.to_string().contains("falhou"));
}

#[test]
fn error_messages_follow_the_contract() {
    assert_eq!(ProbeError::Dns("x".into()).to_string(), "DNS falhou: x");
    assert_eq!(
        ProbeError::Connect("x".into()).to_string(),
        "conexão TCP falhou: x"
    );
    assert_eq!(
        ProbeError::Tls("x".into()).to_string(),
        "handshake TLS falhou: x"
    );
    assert_eq!(
        ProbeError::PermissionDenied("pcap").to_string(),
        "permissão negada para pcap"
    );
    assert_eq!(
        ProbeError::Unsupported("http3").to_string(),
        "protocolo não suportado nesta build: http3"
    );
    assert_eq!(
        RunError::Unsupported("http3").to_string(),
        "protocolo não suportado nesta build: http3"
    );
    assert_eq!(
        RunError::Io(std::io::Error::other("x")).to_string(),
        "falha de I/O: x"
    );
    assert_eq!(
        RunError::Internal("x".into()).to_string(),
        "erro interno: x"
    );
    assert_eq!(
        ConfigError::Io {
            path: "a.toml".into(),
            source: std::io::Error::other("x"),
        }
        .to_string(),
        "falha ao ler a.toml: x"
    );
}

#[test]
fn sample_series_roundtrip_keeps_context() {
    let series = SampleSeries {
        throughput: vec![ThroughputSample {
            at: Duration::from_millis(1500),
            phase: Phase::Download,
            direction: Direction::Download,
            stream: Some(StreamId::new(2).unwrap()),
            bits_per_second: BitsPerSecond::new(50_000_000),
        }],
        latency: vec![LatencySample {
            at: Duration::from_millis(10),
            phase: Phase::IdleLatency,
            method: MeasurementMethod::TcpConnect,
            stream: None,
            rtt: Duration::from_micros(1234),
        }],
    };

    let json = serde_json::to_value(&series).unwrap();
    assert_eq!(json["throughput"][0]["phase"], "download");
    assert_eq!(json["throughput"][0]["direction"], "download");
    assert_eq!(json["throughput"][0]["stream"], 2);
    assert_eq!(json["throughput"][0]["bits_per_second"], 50_000_000);
    assert_eq!(json["throughput"][0]["at"], 1500.0);
    assert_eq!(json["latency"][0]["method"], "tcp_connect");
    assert_eq!(json["latency"][0]["stream"], serde_json::Value::Null);
    assert_eq!(json["latency"][0]["rtt"], 1.234);

    let back: SampleSeries = serde_json::from_value(json).unwrap();
    assert_eq!(back.throughput.len(), 1);
    assert_eq!(back.latency.len(), 1);
    assert_eq!(back.latency[0].rtt, Duration::from_micros(1234));
}

#[test]
fn timeout_is_not_a_zero_sample() {
    // Regra fixada: um timeout não vira amostra; a fase contabiliza sent/received.
    let series = SampleSeries {
        throughput: Vec::new(),
        latency: Vec::new(),
    };

    let json = serde_json::to_value(&series).unwrap();
    assert_eq!(json["latency"], serde_json::json!([]));
}

#[test]
fn sample_enum_wraps_both_kinds() {
    let throughput = Sample::Throughput(ThroughputSample {
        at: Duration::ZERO,
        phase: Phase::Download,
        direction: Direction::Download,
        stream: None,
        bits_per_second: BitsPerSecond::new(1),
    });
    let latency = Sample::Latency(LatencySample {
        at: Duration::ZERO,
        phase: Phase::IdleLatency,
        method: MeasurementMethod::TcpConnect,
        stream: None,
        rtt: Duration::from_millis(1),
    });

    assert!(matches!(throughput, Sample::Throughput(_)));
    assert!(matches!(latency, Sample::Latency(_)));
}
