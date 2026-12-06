//! Carregamento, resolução de defaults e validação da configuração.

pub mod raw;
pub mod validated;

pub use crate::error::{ConfigError, FieldError};
pub use raw::{ProbeBytes, RawConfig};
pub use validated::{
    BenchConfig, BenchProtocol, ColorChoice, Config, DiagnosticsConfig, GeneralConfig, IpFamily,
    MonitorConfig, OutputFormat, Preset, ServerConfig, TestConfig,
};
