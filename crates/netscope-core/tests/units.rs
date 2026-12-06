//! Testes das unidades e enums do domínio.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use netscope_core::phase::{
    Confidence, Direction, Phase, ReportStatus, TerminationReason, TestMode,
};
use netscope_core::units::{
    ApplicationProtocol, BitsPerSecond, ByteCount, Cv, Efficiency, MeasurementMethod,
    OverheadRatio, Percent, ProtocolInfo, ProtocolSelection, Ratio, StreamId, TestId,
    TransportProtocol,
};

#[test]
fn byte_count_parses_decimal_and_binary_units() {
    assert_eq!("25MB".parse::<ByteCount>().unwrap().get(), 25_000_000);
    assert_eq!("25MiB".parse::<ByteCount>().unwrap().get(), 26_214_400);
    assert_eq!("1GB".parse::<ByteCount>().unwrap().get(), 1_000_000_000);
    assert_eq!("1GiB".parse::<ByteCount>().unwrap().get(), 1_073_741_824);
    assert_eq!("25000000".parse::<ByteCount>().unwrap().get(), 25_000_000);
}

#[test]
fn byte_count_rejects_invalid_formats() {
    for invalid in ["", "25XB", "-1MB", "1.5MB", "MB"] {
        assert!(invalid.parse::<ByteCount>().is_err(), "{invalid}");
    }
}

#[test]
fn bits_per_second_parses_decimal_units() {
    assert_eq!("50Mbps".parse::<BitsPerSecond>().unwrap().get(), 50_000_000);
    assert_eq!(
        "1Gbps".parse::<BitsPerSecond>().unwrap().get(),
        1_000_000_000
    );
    assert_eq!("1000bps".parse::<BitsPerSecond>().unwrap().get(), 1_000);
    assert_eq!(
        "50000000".parse::<BitsPerSecond>().unwrap().get(),
        50_000_000
    );
}

#[test]
fn bits_per_second_rejects_invalid_formats() {
    for invalid in ["", "50MB", "-1Mbps", "1.5Mbps"] {
        assert!(invalid.parse::<BitsPerSecond>().is_err(), "{invalid}");
    }
}

#[test]
fn percent_accepts_zero_to_hundred_only() {
    assert_eq!(Percent::new(0.0).unwrap().get(), 0.0);
    assert_eq!(Percent::new(100.0).unwrap().get(), 100.0);
    for invalid in [f64::NAN, f64::INFINITY, -1.0, 100.1] {
        assert!(Percent::new(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn ratio_accepts_zero_to_one_only() {
    assert_eq!(Ratio::new(0.0).unwrap().get(), 0.0);
    assert_eq!(Ratio::new(1.0).unwrap().get(), 1.0);
    for invalid in [f64::NAN, -0.1, 1.1] {
        assert!(Ratio::new(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn cv_accepts_any_non_negative_value() {
    assert_eq!(Cv::new(0.0).unwrap().get(), 0.0);
    assert_eq!(Cv::new(2.5).unwrap().get(), 2.5);
    assert!(Cv::new(-0.1).is_err());
    assert!(Cv::new(f64::NAN).is_err());
}

#[test]
fn overhead_ratio_accepts_one_or_more() {
    assert_eq!(OverheadRatio::new(1.0).unwrap().get(), 1.0);
    assert_eq!(OverheadRatio::new(2.5).unwrap().get(), 2.5);
    assert!(OverheadRatio::new(0.99).is_err());
}

#[test]
fn efficiency_accepts_any_non_negative_value() {
    assert_eq!(Efficiency::new(0.0).unwrap().get(), 0.0);
    assert_eq!(Efficiency::new(2.0).unwrap().get(), 2.0);
    assert!(Efficiency::new(-0.1).is_err());
}

#[test]
fn stream_id_rejects_zero() {
    assert_eq!(StreamId::new(1).unwrap().get(), 1);
    assert!(StreamId::new(0).is_err());
}

#[test]
fn percent_deserialization_validates_bounds() {
    assert_eq!(serde_json::from_str::<Percent>("50").unwrap().get(), 50.0);
    assert!(serde_json::from_str::<Percent>("101").is_err());
    assert!(serde_json::from_str::<Percent>("-1").is_err());
}

#[test]
fn percent_serializes_as_number() {
    let value = serde_json::to_value(Percent::new(50.0).unwrap()).unwrap();
    assert_eq!(value, serde_json::json!(50.0));
}

#[test]
fn stream_id_serializes_as_number_and_rejects_zero() {
    let value = serde_json::to_value(StreamId::new(4).unwrap()).unwrap();
    assert_eq!(value, serde_json::json!(4));
    assert!(serde_json::from_str::<StreamId>("0").is_err());
}

#[test]
fn test_id_serializes_as_uuid_string_and_roundtrips() {
    let id = TestId::new();
    let value = serde_json::to_value(id).unwrap();
    let text = value.as_str().unwrap();
    assert_eq!(text.len(), 36);
    assert_eq!(serde_json::from_value::<TestId>(value).unwrap(), id);
}

#[test]
fn enums_serialize_in_snake_case() {
    assert_eq!(
        serde_json::to_value(Phase::DownloadWarmup).unwrap(),
        serde_json::json!("download_warmup")
    );
    assert_eq!(
        serde_json::to_value(ReportStatus::Complete).unwrap(),
        serde_json::json!("complete")
    );
    assert_eq!(
        serde_json::to_value(TerminationReason::ByteCapReached).unwrap(),
        serde_json::json!("byte_cap_reached")
    );
    assert_eq!(
        serde_json::to_value(ProtocolSelection::Http1).unwrap(),
        serde_json::json!("http1")
    );
    assert_eq!(
        serde_json::to_value(ApplicationProtocol::Http1).unwrap(),
        serde_json::json!("http1")
    );
}

#[test]
fn protocol_info_roundtrips() {
    let info = ProtocolInfo {
        transport: TransportProtocol::Quic,
        application: ApplicationProtocol::Http3,
        congestion_control: Some("cubic".to_owned()),
    };
    let json = serde_json::to_string(&info).unwrap();
    assert_eq!(serde_json::from_str::<ProtocolInfo>(&json).unwrap(), info);
}

#[test]
fn remaining_enums_are_constructible() {
    let _ = (
        Direction::Download,
        TestMode::Duration,
        Confidence::High,
        MeasurementMethod::HttpTtfb,
    );
}
