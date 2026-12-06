//! Configuração validada, usada por todo o restante do programa.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize, Serializer};

use super::raw::{ProbeBytes, RawConfig};
use crate::error::{ConfigError, FieldError};
use crate::phase::TestMode;
use crate::report::Warning;
use crate::units::{BitsPerSecond, ByteCount, Percent, ProtocolSelection};

const CLOUDFLARE_DOWNLOAD_URL: &str = "https://speed.cloudflare.com/__down?bytes={bytes}";
const CLOUDFLARE_UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";
const CLOUDFLARE_DOWNLOAD_CAP: ByteCount = ByteCount::new(200_000_000);
const CLOUDFLARE_UPLOAD_CAP: ByteCount = ByteCount::new(100_000_000);
const DEFAULT_DOWNLOAD_BYTES: ByteCount = ByteCount::new(25_000_000);
const DEFAULT_UPLOAD_BYTES: ByteCount = ByteCount::new(10_000_000);
const DEFAULT_REQUEST_BYTES: ByteCount = ByteCount::new(25_000_000);
const DEFAULT_PROBE_BYTES: ByteCount = ByteCount::new(100_000_000);

/// Preset de servidor de teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// Servidor público da Cloudflare.
    Cloudflare,
    /// Servidor informado explicitamente pelo usuário.
    Custom,
}

/// Formato da saída humana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    /// Saída legível por humanos.
    Human,
    /// Saída JSON.
    Json,
}

/// Política de uso de cor na saída humana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorChoice {
    /// Detecta automaticamente se o terminal aceita cor.
    Auto,
    /// Sempre usa cor.
    Always,
    /// Nunca usa cor.
    Never,
}

/// Família de endereços IP usada nas conexões.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpFamily {
    /// Deixa o sistema operacional escolher.
    Auto,
    /// Somente IPv4.
    Ipv4,
    /// Somente IPv6.
    Ipv6,
}

/// Protocolo HTTP avaliado pelo benchmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchProtocol {
    /// HTTP/1.1.
    Http1,
    /// HTTP/2.
    Http2,
    /// HTTP/3 sobre QUIC.
    Http3,
}

/// Configuração completa, já resolvida e validada.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Config {
    /// Preferências gerais de execução.
    pub general: GeneralConfig,
    /// Servidor e resolução de alvo.
    pub server: ServerConfig,
    /// Parâmetros do teste de throughput.
    pub test: TestConfig,
    /// Diagnósticos habilitados.
    pub diagnostics: DiagnosticsConfig,
    /// Parâmetros do modo monitor.
    pub monitor: MonitorConfig,
    /// Parâmetros do modo benchmark.
    pub bench: BenchConfig,
}

/// Preferências gerais de execução.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeneralConfig {
    /// Tempo limite de cada operação de rede.
    #[serde(with = "humantime_serde")]
    pub timeout: Duration,
    /// Nível de log (`trace`, `debug`, `info`, `warn` ou `error`).
    pub log_level: String,
    /// Formato da saída.
    pub output: OutputFormat,
    /// Política de cor.
    pub color: ColorChoice,
    /// Família de IP preferida.
    pub ip_family: IpFamily,
}

/// Configuração do servidor e do alvo efetivo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServerConfig {
    /// Preset aplicado.
    pub preset: Preset,
    /// URL de download configurada (pode conter `{bytes}`).
    pub download_url: String,
    /// URL de upload configurada.
    pub upload_url: String,
    /// Alvo de latência (`auto` ou `host[:porta]`).
    pub latency_target: String,
    /// Servidor DNS explícito, se houver.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns_server: Option<String>,
    /// SNI explícito, se houver.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sni: Option<String>,
}

/// Parâmetros do teste de throughput.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TestConfig {
    /// Modo do teste.
    pub mode: TestMode,
    /// Protocolo desejado.
    pub protocol: ProtocolSelection,
    /// Número de fluxos paralelos.
    pub streams: u8,
    /// Duração da janela medida.
    #[serde(with = "humantime_serde")]
    pub duration: Duration,
    /// Duração do aquecimento.
    #[serde(with = "humantime_serde")]
    pub warmup: Duration,
    /// Tamanho solicitado por requisição.
    pub request_bytes: ByteCount,
    /// Alvo de download no modo bytes.
    pub download_bytes: ByteCount,
    /// Alvo de upload no modo bytes.
    pub upload_bytes: ByteCount,
    /// Intervalo entre amostras.
    #[serde(with = "humantime_serde")]
    pub sample_interval: Duration,
    /// Cap de download por direção.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_download_bytes: Option<ByteCount>,
    /// Cap de upload por direção.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_upload_bytes: Option<ByteCount>,
}

/// Diagnósticos habilitados e seus alvos.
#[allow(clippy::struct_excessive_bools)] // a seção TOML expõe cada diagnóstico como um booleano
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosticsConfig {
    /// Mede resolução DNS.
    pub dns: bool,
    /// Mede latência com ICMP.
    pub icmp: bool,
    /// Mede o tempo de conexão TCP.
    pub tcp_connect: bool,
    /// Mede o handshake TLS.
    pub tls: bool,
    /// Mede o tempo até o primeiro byte.
    pub ttfb: bool,
    /// Mede bufferbloat sob carga.
    pub bufferbloat: bool,
    /// Mede a rota com traceroute.
    pub traceroute: bool,
    /// Coleta metadados de pacotes com pcap.
    pub pcap: bool,
    /// Compara o resolvedor configurado com o do sistema.
    pub dns_compare: bool,
    /// Alvo TCP customizado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcp_target: Option<String>,
    /// Habilita echo UDP.
    pub udp: bool,
    /// Alvo do echo UDP.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub udp_target: Option<String>,
}

/// Parâmetros do modo monitor.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonitorConfig {
    /// Intervalo entre verificações.
    #[serde(with = "humantime_serde")]
    pub interval: Duration,
    /// Número de verificações (`0` significa sem limite).
    pub count: u32,
    /// Arquivo JSONL de histórico.
    pub history: String,
    /// Janela medida de cada verificação.
    #[serde(with = "humantime_serde")]
    pub probe_duration: Duration,
    /// Cap de bytes por verificação (`None` significa sem cap).
    #[serde(serialize_with = "probe_bytes::serialize")]
    pub probe_bytes: Option<ByteCount>,
    /// Número de amostras de latência por verificação.
    pub latency_samples: u32,
    /// Limiar mínimo de download.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_download: Option<BitsPerSecond>,
    /// Limiar máximo de latência p95.
    #[serde(
        default,
        with = "humantime_serde::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_latency: Option<Duration>,
    /// Limiar máximo de perda.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_loss: Option<Percent>,
}

/// Parâmetros do modo benchmark.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BenchConfig {
    /// Número de execuções por combinação.
    pub runs: u32,
    /// Protocolos avaliados.
    pub protocols: Vec<BenchProtocol>,
    /// Cadeia de contagens de fluxos.
    pub streams: Vec<u8>,
}

mod probe_bytes {
    use std::option::Option;

    use super::{ByteCount, Serializer};

    #[allow(clippy::ref_option)] // assinatura exigida por serde(serialize_with)
    pub(super) fn serialize<S: Serializer>(
        value: &Option<ByteCount>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(bytes) => serializer.serialize_u64(bytes.get()),
            None => serializer.serialize_str("none"),
        }
    }
}

impl Config {
    /// Carrega a configuração de uma string TOML.
    ///
    /// # Errors
    ///
    /// Retorna [`ConfigError::Parse`] para TOML inválido ou
    /// [`ConfigError::Invalid`] para campos semanticamente inválidos.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        Self::from_toml_at(text, Path::new("<config>"))
    }

    /// Carrega a configuração de um arquivo TOML.
    ///
    /// # Errors
    ///
    /// Retorna [`ConfigError::Io`] quando o arquivo não pode ser lido e as
    /// mesmas variantes de [`Config::from_toml`] para conteúdo inválido.
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml_at(&text, path)
    }

    fn from_toml_at(text: &str, path: &Path) -> Result<Self, ConfigError> {
        let raw: RawConfig = toml::from_str(text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        Self::try_from(raw)
    }

    /// Avisos não fatais derivados da configuração.
    #[must_use]
    pub fn warnings(&self) -> Vec<Warning> {
        Vec::new()
    }
}

impl TryFrom<RawConfig> for Config {
    type Error = ConfigError;

    #[allow(clippy::too_many_lines)] // defaults das seis seções ficam visíveis num só lugar
    fn try_from(raw: RawConfig) -> Result<Self, ConfigError> {
        let RawConfig {
            general,
            server,
            test,
            diagnostics,
            monitor,
            bench,
        } = raw;

        let preset = server.preset.unwrap_or(Preset::Cloudflare);
        let (default_download, default_upload) = match preset {
            Preset::Cloudflare => (Some(CLOUDFLARE_DOWNLOAD_URL), Some(CLOUDFLARE_UPLOAD_URL)),
            Preset::Custom => (None, None),
        };
        let download_url = server
            .download_url
            .or_else(|| default_download.map(str::to_owned));
        let upload_url = server
            .upload_url
            .or_else(|| default_upload.map(str::to_owned));

        let mut errors = Vec::new();
        if download_url.is_none() {
            errors.push(FieldError {
                field: "server.download_url".to_owned(),
                reason: "obrigatória quando preset = custom".to_owned(),
            });
        }
        if upload_url.is_none() {
            errors.push(FieldError {
                field: "server.upload_url".to_owned(),
                reason: "obrigatória quando preset = custom".to_owned(),
            });
        }
        if !errors.is_empty() {
            return Err(ConfigError::Invalid { errors });
        }

        let Some(download_url) = download_url else {
            return Err(ConfigError::Invalid { errors });
        };
        let Some(upload_url) = upload_url else {
            return Err(ConfigError::Invalid { errors });
        };

        let parsed_download =
            url::Url::parse(&download_url).map_err(|error| ConfigError::Invalid {
                errors: vec![FieldError {
                    field: "server.download_url".to_owned(),
                    reason: format!("URL inválida: {error}"),
                }],
            })?;
        let host = parsed_download.host_str().unwrap_or_default();
        let cloudflare = host.eq_ignore_ascii_case("speed.cloudflare.com");
        let default_download_cap = cloudflare.then_some(CLOUDFLARE_DOWNLOAD_CAP);
        let default_upload_cap = cloudflare.then_some(CLOUDFLARE_UPLOAD_CAP);

        Ok(Self {
            general: GeneralConfig {
                timeout: general.timeout.unwrap_or(Duration::from_secs(5)),
                log_level: general.log_level.unwrap_or_else(|| "info".to_owned()),
                output: general.output.unwrap_or(OutputFormat::Human),
                color: general.color.unwrap_or(ColorChoice::Auto),
                ip_family: general.ip_family.unwrap_or(IpFamily::Auto),
            },
            server: ServerConfig {
                preset,
                download_url,
                upload_url,
                latency_target: server.latency_target.unwrap_or_else(|| "auto".to_owned()),
                dns_server: server.dns_server,
                sni: server.sni,
            },
            test: TestConfig {
                mode: test.mode.unwrap_or(TestMode::Duration),
                protocol: test.protocol.unwrap_or(ProtocolSelection::Auto),
                streams: test.streams.unwrap_or(4),
                duration: test.duration.unwrap_or(Duration::from_secs(10)),
                warmup: test.warmup.unwrap_or(Duration::from_secs(1)),
                request_bytes: test.request_bytes.unwrap_or(DEFAULT_REQUEST_BYTES),
                download_bytes: test.download_bytes.unwrap_or(DEFAULT_DOWNLOAD_BYTES),
                upload_bytes: test.upload_bytes.unwrap_or(DEFAULT_UPLOAD_BYTES),
                sample_interval: test.sample_interval.unwrap_or(Duration::from_millis(100)),
                max_download_bytes: test.max_download_bytes.or(default_download_cap),
                max_upload_bytes: test.max_upload_bytes.or(default_upload_cap),
            },
            diagnostics: DiagnosticsConfig {
                dns: diagnostics.dns.unwrap_or(true),
                icmp: diagnostics.icmp.unwrap_or(true),
                tcp_connect: diagnostics.tcp_connect.unwrap_or(true),
                tls: diagnostics.tls.unwrap_or(true),
                ttfb: diagnostics.ttfb.unwrap_or(true),
                bufferbloat: diagnostics.bufferbloat.unwrap_or(true),
                traceroute: diagnostics.traceroute.unwrap_or(false),
                pcap: diagnostics.pcap.unwrap_or(false),
                dns_compare: diagnostics.dns_compare.unwrap_or(false),
                tcp_target: diagnostics.tcp_target,
                udp: diagnostics.udp.unwrap_or(false),
                udp_target: diagnostics.udp_target,
            },
            monitor: MonitorConfig {
                interval: monitor.interval.unwrap_or(Duration::from_secs(300)),
                count: monitor.count.unwrap_or(0),
                history: monitor
                    .history
                    .unwrap_or_else(|| "netscope-history.jsonl".to_owned()),
                probe_duration: monitor.probe_duration.unwrap_or(Duration::from_secs(3)),
                probe_bytes: match monitor.probe_bytes {
                    None => Some(DEFAULT_PROBE_BYTES),
                    Some(ProbeBytes::Unlimited) => None,
                    Some(ProbeBytes::Bytes(bytes)) => Some(bytes),
                },
                latency_samples: monitor.latency_samples.unwrap_or(30),
                min_download: monitor.min_download,
                max_latency: monitor.max_latency,
                max_loss: monitor.max_loss,
            },
            bench: BenchConfig {
                runs: bench.runs.unwrap_or(10),
                protocols: bench
                    .protocols
                    .unwrap_or_else(|| vec![BenchProtocol::Http1]),
                streams: bench.streams.unwrap_or_else(|| vec![1, 2, 4, 8]),
            },
        })
    }
}
