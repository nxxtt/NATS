//! Carregamento, resolução de defaults e validação da configuração.

pub mod raw;
pub mod target;
pub mod validated;

pub use crate::error::{ConfigError, FieldError};
pub use raw::{ProbeBytes, RawConfig};
pub use target::{HostPort, HostPortError, parse_host_port};
pub use validated::{
    BenchConfig, BenchProtocol, ColorChoice, Config, DiagnosticsConfig, GeneralConfig, IpFamily,
    MonitorConfig, OutputFormat, Preset, ProtocolFeatures, ServerConfig, TestConfig,
    default_bench_protocols, validate_protocol_features,
};
