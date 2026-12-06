//! Formas cruas do TOML, antes da validação semântica.

use std::fmt;
use std::time::Duration;

use serde::de::Visitor;
use serde::{Deserialize, Deserializer};

use super::validated::{BenchProtocol, ColorChoice, IpFamily, OutputFormat, Preset};
use crate::phase::TestMode;
use crate::units::{BitsPerSecond, ByteCount, Percent, ProtocolSelection};

/// Conteúdo completo do arquivo TOML, sem defaults aplicados.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawConfig {
    /// Seção `[general]`.
    #[serde(default)]
    pub general: RawGeneral,
    /// Seção `[server]`.
    #[serde(default)]
    pub server: RawServer,
    /// Seção `[test]`.
    #[serde(default)]
    pub test: RawTest,
    /// Seção `[diagnostics]`.
    #[serde(default)]
    pub diagnostics: RawDiagnostics,
    /// Seção `[monitor]`.
    #[serde(default)]
    pub monitor: RawMonitor,
    /// Seção `[bench]`.
    #[serde(default)]
    pub bench: RawBench,
}

/// Seção `[general]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGeneral {
    /// Tempo limite de cada operação de rede.
    #[serde(default, with = "humantime_serde::option")]
    pub timeout: Option<Duration>,
    /// Nível de log.
    pub log_level: Option<String>,
    /// Formato da saída.
    pub output: Option<OutputFormat>,
    /// Política de cor.
    pub color: Option<ColorChoice>,
    /// Família de IP preferida.
    pub ip_family: Option<IpFamily>,
}

/// Seção `[server]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawServer {
    /// Preset de servidor.
    pub preset: Option<Preset>,
    /// URL de download.
    pub download_url: Option<String>,
    /// URL de upload.
    pub upload_url: Option<String>,
    /// Alvo de latência.
    pub latency_target: Option<String>,
    /// Servidor DNS explícito.
    pub dns_server: Option<String>,
    /// SNI explícito.
    pub sni: Option<String>,
}

/// Seção `[test]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTest {
    /// Modo do teste.
    pub mode: Option<TestMode>,
    /// Protocolo desejado.
    pub protocol: Option<ProtocolSelection>,
    /// Número de fluxos paralelos.
    pub streams: Option<u8>,
    /// Duração da janela medida.
    #[serde(default, with = "humantime_serde::option")]
    pub duration: Option<Duration>,
    /// Duração do aquecimento.
    #[serde(default, with = "humantime_serde::option")]
    pub warmup: Option<Duration>,
    /// Tamanho solicitado por requisição.
    pub request_bytes: Option<ByteCount>,
    /// Alvo de download no modo bytes.
    pub download_bytes: Option<ByteCount>,
    /// Alvo de upload no modo bytes.
    pub upload_bytes: Option<ByteCount>,
    /// Intervalo entre amostras.
    #[serde(default, with = "humantime_serde::option")]
    pub sample_interval: Option<Duration>,
    /// Cap de download.
    pub max_download_bytes: Option<ByteCount>,
    /// Cap de upload.
    pub max_upload_bytes: Option<ByteCount>,
}

/// Seção `[diagnostics]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawDiagnostics {
    /// Mede resolução DNS.
    pub dns: Option<bool>,
    /// Mede latência com ICMP.
    pub icmp: Option<bool>,
    /// Mede o tempo de conexão TCP.
    pub tcp_connect: Option<bool>,
    /// Mede o handshake TLS.
    pub tls: Option<bool>,
    /// Mede o tempo até o primeiro byte.
    pub ttfb: Option<bool>,
    /// Mede bufferbloat.
    pub bufferbloat: Option<bool>,
    /// Mede a rota com traceroute.
    pub traceroute: Option<bool>,
    /// Coleta metadados com pcap.
    pub pcap: Option<bool>,
    /// Compara resolvedores DNS.
    pub dns_compare: Option<bool>,
    /// Alvo TCP customizado.
    pub tcp_target: Option<String>,
    /// Habilita echo UDP.
    pub udp: Option<bool>,
    /// Alvo do echo UDP.
    pub udp_target: Option<String>,
}

/// Seção `[monitor]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMonitor {
    /// Intervalo entre verificações.
    #[serde(default, with = "humantime_serde::option")]
    pub interval: Option<Duration>,
    /// Número de verificações.
    pub count: Option<u32>,
    /// Arquivo de histórico.
    pub history: Option<String>,
    /// Janela medida de cada verificação.
    #[serde(default, with = "humantime_serde::option")]
    pub probe_duration: Option<Duration>,
    /// Cap de bytes por verificação.
    pub probe_bytes: Option<ProbeBytes>,
    /// Número de amostras de latência.
    pub latency_samples: Option<u32>,
    /// Limiar mínimo de download.
    pub min_download: Option<BitsPerSecond>,
    /// Limiar máximo de latência p95.
    #[serde(default, with = "humantime_serde::option")]
    pub max_latency: Option<Duration>,
    /// Limiar máximo de perda.
    pub max_loss: Option<Percent>,
}

/// Seção `[bench]` crua.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawBench {
    /// Número de execuções por combinação.
    pub runs: Option<u32>,
    /// Protocolos avaliados.
    pub protocols: Option<Vec<BenchProtocol>>,
    /// Cadeia de contagens de fluxos.
    pub streams: Option<Vec<u8>>,
}

/// Valor de `monitor.probe_bytes`: um tamanho ou ausência de cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeBytes {
    /// Sem limite de bytes (`"none"` ou `"unlimited"`).
    Unlimited,
    /// Limite explícito em bytes.
    Bytes(ByteCount),
}

impl<'de> Deserialize<'de> for ProbeBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ProbeBytesVisitor;

        impl Visitor<'_> for ProbeBytesVisitor {
            type Value = ProbeBytes;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("um tamanho em bytes, \"none\" ou \"unlimited\"")
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(ProbeBytes::Bytes(ByteCount::new(value)))
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
                u64::try_from(value)
                    .map(ByteCount::new)
                    .map(ProbeBytes::Bytes)
                    .map_err(|_| E::custom("probe_bytes não pode ser negativo"))
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("unlimited") {
                    return Ok(ProbeBytes::Unlimited);
                }
                value
                    .parse::<ByteCount>()
                    .map(ProbeBytes::Bytes)
                    .map_err(E::custom)
            }
        }

        deserializer.deserialize_any(ProbeBytesVisitor)
    }
}
