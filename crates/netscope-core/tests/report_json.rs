#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use netscope_core::phase::{
    Confidence, Direction, Phase, ReportStatus, TerminationReason, TestMode,
};
use netscope_core::report::*;
use netscope_core::sample::{LatencySample, SampleSeries, ThroughputSample};
use netscope_core::units::{
    ApplicationProtocol, BitsPerSecond, ByteCount, Cv, Efficiency, MeasurementMethod,
    OverheadRatio, Percent, ProtocolInfo, ProtocolSelection, Ratio, SignedMillis, StreamId, TestId,
    TransportProtocol,
};
use time::macros::datetime;

fn percent(value: f64) -> Percent {
    Percent::new(value).unwrap()
}

fn interval(lower: u64, upper: u64) -> Interval<Duration> {
    Interval {
        lower: Duration::from_millis(lower),
        upper: Duration::from_millis(upper),
        level: percent(95.0),
    }
}

fn target() -> TargetSummary {
    TargetSummary {
        spec: TargetSpec {
            preset: Some("cloudflare".to_owned()),
            server: "cloudflare".to_owned(),
            download_url: "https://speed.cloudflare.com/__down?bytes={bytes}".to_owned(),
            upload_url: "https://speed.cloudflare.com/__up".to_owned(),
            latency_target: "auto".to_owned(),
            sni: Some("speed.cloudflare.com".to_owned()),
            dns_server: None,
        },
        download_url_resolved: None,
    }
}

fn latency_stats() -> LatencyStats {
    LatencyStats {
        method: MeasurementMethod::TcpConnect,
        sent: 10,
        n: 10,
        min: Duration::from_millis(1),
        p50: Duration::from_millis(1),
        p90: Duration::from_millis(2),
        p95: Duration::from_millis(2),
        p99: Duration::from_millis(3),
        max: Duration::from_millis(3),
        jitter_mad: Some(Duration::from_millis(1)),
        loss: Some(percent(0.0)),
        loss_ci: None,
        loss_ci_reason: None,
        ci95: Some(LatencyCi {
            p50: interval(1, 2),
            p95: interval(2, 3),
            p99: interval(3, 4),
        }),
        ci_reason: None,
    }
}

fn direction_report() -> DirectionReport {
    let rates = TransferRates {
        payload_goodput: BitsPerSecond::new(1_000_000),
        application: Some(BitsPerSecond::new(950_000)),
        transport_payload: BitsPerSecond::new(1_100_000),
    };

    DirectionReport {
        requested_duration: Duration::from_secs(10),
        effective_duration: Duration::from_millis(1234),
        bytes: ByteCount::new(1_000_000),
        application_bytes: Some(ByteCount::new(950_000)),
        transport_bytes: ByteCount::new(1_100_000),
        warmup_bytes: ByteCount::new(500_000),
        rates,
        protocol: Some(ProtocolInfo {
            transport: TransportProtocol::Tcp,
            application: ApplicationProtocol::Http1,
            congestion_control: None,
        }),
        steady_state: Some(BitsPerSecond::new(900_000)),
        peak: Some(BitsPerSecond::new(1_050_000)),
        ramp_up: Some(Duration::from_millis(200)),
        variability: Some(ThroughputVariability {
            n: 10,
            min: BitsPerSecond::new(800_000),
            max: BitsPerSecond::new(1_000_000),
            p10: BitsPerSecond::new(820_000),
            p90: BitsPerSecond::new(980_000),
            cv: Cv::new(0.1).unwrap(),
            discarded_samples: 0,
            ci95: Some(Interval {
                lower: BitsPerSecond::new(800_000),
                upper: BitsPerSecond::new(1_000_000),
                level: percent(95.0),
            }),
            ci_reason: None,
        }),
        streams: vec![StreamReport {
            stream_id: StreamId::new(1).unwrap(),
            negotiated: None,
            bytes: ByteCount::new(1_000_000),
            application_bytes: None,
            transport_bytes: ByteCount::new(1_100_000),
            effective_duration: Duration::from_millis(1234),
            rates,
            ttfb: Some(PhaseStats {
                n: 1,
                p50: Duration::from_millis(5),
                p95: Duration::from_millis(6),
            }),
            signals: Some(ResponseSignals {
                age: Some(1),
                cache_status: None,
                content_encoding: Some("gzip".to_owned()),
            }),
            requests: 1,
            reconnects: 0,
            termination: TerminationReason::ByteTargetReached,
            error: None,
        }],
        fairness: Some(Ratio::new(1.0).unwrap()),
        termination: TerminationReason::ByteTargetReached,
        requests: 1,
        reconnects: 0,
        server_confirmed_bytes: Some(ByteCount::new(1_000_000)),
    }
}

fn app_traffic() -> TrafficReport {
    TrafficReport {
        app: AppTrafficReport {
            payload_bytes: ByteCount::new(1_000_000),
            header_bytes: Some(ByteCount::new(10_000)),
            by_phase: vec![PhaseTraffic {
                phase: Phase::Download,
                payload_bytes: ByteCount::new(1_000_000),
                header_bytes: Some(ByteCount::new(10_000)),
            }],
            by_stream: vec![StreamTraffic {
                stream: StreamId::new(1).unwrap(),
                payload_bytes: ByteCount::new(1_000_000),
                header_bytes: None,
            }],
            stalls: 0,
            burstiness: Some(Cv::new(0.5).unwrap()),
            overhead_ratio: Some(OverheadRatio::new(1.01).unwrap()),
        },
        pcap: None,
    }
}

fn minimal_report() -> Report {
    Report {
        schema_version: SCHEMA_VERSION,
        test_id: TestId::default(),
        started_at: datetime!(2026-12-06 12:00:00 UTC),
        target: target(),
        protocol: None,
        mode: TestMode::Duration,
        status: ReportStatus::Complete,
        throughput: None,
        latency: None,
        diagnostics: None,
        traffic: None,
        bufferbloat: None,
        quality: QualityReport {
            confidence: Confidence::High,
            limitations: vec![],
            notes: vec![],
        },
        errors: vec![],
        warnings: vec![],
        samples: None,
    }
}

fn full_report() -> Report {
    Report {
        schema_version: SCHEMA_VERSION,
        test_id: TestId::default(),
        started_at: datetime!(2026-12-06 12:00:00 UTC),
        target: target(),
        protocol: Some(ProtocolInfo {
            transport: TransportProtocol::Tcp,
            application: ApplicationProtocol::Http1,
            congestion_control: None,
        }),
        mode: TestMode::Duration,
        status: ReportStatus::Complete,
        throughput: Some(ThroughputReport {
            download: Some(direction_report()),
            upload: None,
        }),
        latency: Some(LatencySeriesReport {
            idle: Some(latency_stats()),
            loaded_down: None,
            loaded_up: None,
        }),
        diagnostics: None,
        traffic: Some(app_traffic()),
        bufferbloat: Some(BufferbloatReport {
            download: Some(BufferbloatDirection {
                idle: Some(latency_stats()),
                loaded: Some(latency_stats()),
                delta_p50: Some(SignedMillis::new(5)),
                delta_p95: None,
                delta_p99: None,
                grade: Some(BufferbloatGrade::A),
                status: BufferbloatStatus::Valid,
                tail_warning: false,
                saturated_for: Some(Duration::from_secs(5)),
                load_fraction: Some(Ratio::new(0.9).unwrap()),
                notes: vec![],
            }),
            upload: None,
        }),
        quality: QualityReport {
            confidence: Confidence::High,
            limitations: vec![Limitation {
                kind: LimitationKind::FewSamples,
                severity: Severity::Info,
                detail: "poucas amostras".to_owned(),
            }],
            notes: vec![],
        },
        errors: vec![],
        warnings: vec![],
        samples: Some(SampleSeries {
            throughput: vec![ThroughputSample {
                at: Duration::from_millis(100),
                phase: Phase::Download,
                direction: Direction::Download,
                stream: None,
                bits_per_second: BitsPerSecond::new(1_000_000),
            }],
            latency: vec![LatencySample {
                at: Duration::from_millis(200),
                phase: Phase::IdleLatency,
                method: MeasurementMethod::TcpConnect,
                stream: None,
                rtt: Duration::from_millis(12),
            }],
        }),
    }
}

fn diagnostics_report() -> DiagnosticsReport {
    DiagnosticsReport {
        schema_version: SCHEMA_VERSION,
        started_at: datetime!(2026-12-06 12:00:00 UTC),
        target: target(),
        status: ReportStatus::Complete,
        dns: Some(DnsDiagnostics {
            a: Some(PhaseDiagnostics {
                method: MeasurementMethod::DnsLookup,
                stats: Some(PhaseStats {
                    n: 3,
                    p50: Duration::from_millis(5),
                    p95: Duration::from_millis(7),
                }),
                rcode: Some(DnsRcode::NoError),
                error: None,
            }),
            aaaa: None,
            resolver: "1.1.1.1:53".to_owned(),
            system_resolver: None,
            comparison: None,
        }),
        tcp: Some(PhaseDiagnostics {
            method: MeasurementMethod::TcpConnect,
            stats: None,
            rcode: None,
            error: None,
        }),
        tls: Some(TlsDiagnostics {
            handshake: Some(Duration::from_millis(20)),
            version: Some("TLS 1.3".to_owned()),
            cipher_suite: None,
            alpn: Some("h2".to_owned()),
            certificate: Some(CertificateSummary {
                subject: "CN=example.com".to_owned(),
                issuer: "CN=CA".to_owned(),
                not_before: datetime!(2026-01-01 00:00:00 UTC),
                not_after: datetime!(2027-01-01 00:00:00 UTC),
                days_remaining: 365,
            }),
            error: None,
        }),
        ttfb: None,
        icmp: None,
        udp: None,
        tcp_target: Some("speed.cloudflare.com:443".to_owned()),
        udp_target: None,
        traceroute: Some(vec![TracerouteHop {
            ttl: 1,
            addr: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            rtts: vec![Duration::from_millis(5)],
            rtt_median: Some(Duration::from_millis(5)),
            sent: 3,
            received: 3,
            loss: Some(percent(0.0)),
        }]),
        errors: vec![],
        warnings: vec![],
    }
}

fn bench_report() -> BenchReport {
    BenchReport {
        schema_version: SCHEMA_VERSION,
        started_at: datetime!(2026-12-06 12:00:00 UTC),
        seed: 42,
        target: target(),
        plan: BenchPlanSummary {
            mode: TestMode::Duration,
            duration: Duration::from_secs(10),
            warmup: Duration::from_secs(1),
            download_bytes: None,
            upload_bytes: None,
            request_bytes: ByteCount::new(25_000_000),
            sample_interval: Duration::from_millis(100),
            max_download_bytes: None,
            max_upload_bytes: None,
        },
        status: ReportStatus::Complete,
        runs: vec![BenchRun {
            test_id: TestId::default(),
            protocol: ProtocolSelection::Http1,
            streams: 1,
            download: None,
            upload: None,
            status: ReportStatus::Complete,
            errors: vec![],
            warnings: vec![],
        }],
        summary: vec![BenchSummary {
            protocol: ProtocolSelection::Http1,
            streams: 1,
            direction: Direction::Download,
            n: 3,
            median: BitsPerSecond::new(1_000_000),
            iqr: BitsPerSecond::new(100_000),
            min: BitsPerSecond::new(900_000),
            max: BitsPerSecond::new(1_100_000),
            ci95: None,
            ci_reason: None,
            efficiency: Some(Efficiency::new(0.9).unwrap()),
            efficiency_n: 2,
            plateau: Some(true),
        }],
    }
}

fn monitor_report() -> MonitorRecord {
    MonitorRecord {
        schema_version: SCHEMA_VERSION,
        started_at: datetime!(2026-12-06 12:00:00 UTC),
        target: target(),
        protocol: None,
        probe: MonitorProbe {
            duration: Duration::from_secs(3),
            bytes: None,
            latency_samples: 30,
            sample_interval: Duration::from_millis(100),
            streams: 4,
            protocol: ProtocolSelection::Auto,
            request_bytes: ByteCount::new(25_000_000),
        },
        status: ReportStatus::Complete,
        metrics: MonitorMetrics {
            dns: Some(PhaseStats {
                n: 1,
                p50: Duration::from_millis(5),
                p95: Duration::from_millis(6),
            }),
            tcp: None,
            download: None,
            latency: Some(latency_stats()),
        },
        violations: vec![ThresholdViolation {
            metric: ThresholdMetric::Download,
            threshold: "50Mbps".to_owned(),
            observed: "10Mbps".to_owned(),
        }],
        errors: vec![],
        warnings: vec![],
    }
}

#[test]
fn report_minimal_shape_is_stable() {
    let value = serde_json::to_value(minimal_report()).unwrap();

    assert_eq!(value["schema_version"].as_u64(), Some(1));
    assert!(value["throughput"].is_null());
    assert!(value["protocol"].is_null());
    assert!(value["diagnostics"].is_null());
    assert!(value["samples"].is_null());
    assert!(value["target"].get("spec").is_none());
    assert_eq!(
        value["target"]["download_url"].as_str(),
        Some("https://speed.cloudflare.com/__down?bytes={bytes}")
    );
    assert!(value["started_at"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn report_duration_fields_are_milliseconds() {
    let value = serde_json::to_value(full_report()).unwrap();
    let download = &value["throughput"]["download"];

    assert_eq!(download["effective_duration"].as_f64(), Some(1234.0));
    assert_eq!(download["requested_duration"].as_f64(), Some(10_000.0));
    assert_eq!(download["streams"][0]["ttfb"]["p50"].as_f64(), Some(5.0));
    assert_eq!(value["latency"]["idle"]["min"].as_f64(), Some(1.0));
    assert_eq!(
        value["latency"]["idle"]["ci95"]["p50"]["lower"].as_f64(),
        Some(1.0)
    );
    assert_eq!(
        value["samples"]["throughput"][0]["at"].as_f64(),
        Some(100.0)
    );
    assert_eq!(value["samples"]["latency"][0]["rtt"].as_f64(), Some(12.0));
}

#[test]
fn report_full_roundtrips() {
    let value = serde_json::to_value(full_report()).unwrap();
    let parsed: Report = serde_json::from_value(value.clone()).unwrap();
    let again = serde_json::to_value(parsed).unwrap();

    assert_eq!(value, again);
}

#[test]
fn report_serialization_is_finite() {
    let text = serde_json::to_string(&full_report()).unwrap();

    assert!(!text.contains("NaN"));
    assert!(!text.contains("Infinity"));
}

#[test]
fn report_enum_and_option_shapes() {
    let value = serde_json::to_value(full_report()).unwrap();

    assert_eq!(value["mode"], "duration");
    assert_eq!(value["status"], "complete");
    assert_eq!(value["traffic"]["app"]["by_phase"][0]["phase"], "download");
    assert_eq!(
        value["bufferbloat"]["download"]["delta_p50"].as_i64(),
        Some(5)
    );
    assert_eq!(value["quality"]["limitations"][0]["kind"], "few_samples");
}

#[test]
fn diagnostics_report_shape_is_stable() {
    let value = serde_json::to_value(diagnostics_report()).unwrap();

    assert_eq!(value["dns"]["a"]["stats"]["p50"].as_f64(), Some(5.0));
    assert_eq!(value["dns"]["a"]["rcode"], "no_error");
    assert!(
        value["tls"]["certificate"]["not_before"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
    assert_eq!(value["traceroute"][0]["rtts"][0].as_f64(), Some(5.0));
    assert!(value["icmp"].is_null());
}

#[test]
fn bench_report_shape_is_stable() {
    let value = serde_json::to_value(bench_report()).unwrap();

    assert_eq!(value["seed"].as_u64(), Some(42));
    assert_eq!(value["plan"]["sample_interval"].as_f64(), Some(100.0));
    assert_eq!(value["runs"][0]["protocol"], "http1");
    assert_eq!(value["summary"][0]["median"].as_u64(), Some(1_000_000));
    assert_eq!(value["summary"][0]["efficiency"].as_f64(), Some(0.9));
}

#[test]
fn monitor_report_shape_is_stable() {
    let value = serde_json::to_value(monitor_report()).unwrap();

    assert!(value["probe"]["bytes"].is_null());
    assert_eq!(value["probe"]["duration"].as_f64(), Some(3000.0));
    assert_eq!(value["metrics"]["latency"]["p95"].as_f64(), Some(2.0));
    assert_eq!(value["violations"][0]["metric"], "download");
}
