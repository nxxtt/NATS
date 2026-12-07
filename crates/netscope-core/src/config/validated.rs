//! Configuração validada, usada por todo o restante do programa.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize, Serializer};

use super::raw::{ProbeBytes, RawConfig};
use super::target::{HostPort, parse_host_port};
use crate::error::{ConfigError, FieldError};
use crate::phase::TestMode;
use crate::report::{Warning, WarningCode};
use crate::units::{BitsPerSecond, ByteCount, Percent, ProtocolSelection};

const CLOUDFLARE_DOWNLOAD_URL: &str = "https://speed.cloudflare.com/__down?bytes={bytes}";
const CLOUDFLARE_UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";
const CLOUDFLARE_DOWNLOAD_CAP: ByteCount = ByteCount::new(200_000_000);
const CLOUDFLARE_UPLOAD_CAP: ByteCount = ByteCount::new(100_000_000);
const DEFAULT_DOWNLOAD_BYTES: ByteCount = ByteCount::new(25_000_000);
const DEFAULT_UPLOAD_BYTES: ByteCount = ByteCount::new(10_000_000);
const DEFAULT_REQUEST_BYTES: ByteCount = ByteCount::new(25_000_000);
const DEFAULT_PROBE_BYTES: ByteCount = ByteCount::new(100_000_000);
const MAX_CLOUDFLARE_DOWNLOAD_CAP: ByteCount = ByteCount::new(2_000_000_000);
const MAX_CLOUDFLARE_UPLOAD_CAP: ByteCount = ByteCount::new(1_000_000_000);
const MIN_DURATION: Duration = Duration::from_secs(1);
const MAX_DURATION: Duration = Duration::from_secs(300);
const MIN_SAMPLE_INTERVAL: Duration = Duration::from_millis(100);
const MAX_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const MIN_REQUEST_BYTES: ByteCount = ByteCount::new(1_000_000);
const MAX_REQUEST_BYTES: ByteCount = ByteCount::new(1_000_000_000);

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

impl ServerConfig {
    /// SNI efetivo: explícito ou hostname de `download_url` em HTTPS.
    #[must_use]
    pub fn effective_sni(&self) -> Option<String> {
        let parsed = url::Url::parse(&self.download_url).ok()?;
        if parsed.scheme() != "https" {
            return None;
        }
        let host = match parsed.host()? {
            url::Host::Domain(host) => host.to_owned(),
            url::Host::Ipv4(_) | url::Host::Ipv6(_) => return None,
        };
        Some(self.sni.clone().unwrap_or(host))
    }
}

fn download_endpoint(server: &ServerConfig) -> Option<(String, Option<u16>)> {
    let parsed = url::Url::parse(&server.download_url).ok()?;
    Some((
        parsed.host_str()?.to_owned(),
        parsed.port_or_known_default(),
    ))
}

fn is_hostname(value: &str) -> bool {
    !value.is_empty() && matches!(url::Host::parse(value), Ok(url::Host::Domain(_)))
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
        let Some(sni) = self.server.effective_sni() else {
            return Vec::new();
        };
        let host = url::Url::parse(&self.server.download_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        match host {
            Some(host) if !sni.eq_ignore_ascii_case(&host) => vec![Warning {
                code: WarningCode::SniMismatch,
                message: format!("SNI `{sni}` difere do host `{host}` de download_url"),
            }],
            _ => Vec::new(),
        }
    }

    /// Alvo de latência efetivo (`auto` resolve para `download_url`).
    #[must_use]
    pub fn effective_latency_target(&self) -> Option<HostPort> {
        let (host, port) = download_endpoint(&self.server)?;
        if self.server.latency_target == "auto" {
            return Some(HostPort { host, port });
        }
        let target = parse_host_port(&self.server.latency_target).ok()?;
        Some(HostPort {
            host: target.host,
            port: target.port.or(port),
        })
    }

    /// Alvo TCP efetivo (herda host/porta de `download_url` quando omitido).
    #[must_use]
    pub fn effective_tcp_target(&self) -> Option<HostPort> {
        let (host, port) = download_endpoint(&self.server)?;
        match &self.diagnostics.tcp_target {
            Some(raw) => {
                let target = parse_host_port(raw).ok()?;
                Some(HostPort {
                    host: target.host,
                    port: target.port.or(port),
                })
            }
            None => Some(HostPort { host, port }),
        }
    }

    /// Alvo UDP efetivo, quando configurado.
    #[must_use]
    pub fn effective_udp_target(&self) -> Option<HostPort> {
        parse_host_port(self.diagnostics.udp_target.as_deref()?).ok()
    }

    /// Servidor DNS efetivo, quando configurado (porta 53 por default).
    #[must_use]
    pub fn effective_dns_server(&self) -> Option<HostPort> {
        let mut target = parse_host_port(self.server.dns_server.as_deref()?).ok()?;
        target.port = Some(target.port.unwrap_or(53));
        Some(target)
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

        let parsed_download = download_url
            .as_deref()
            .and_then(|raw| parse_url(raw, "server.download_url", &mut errors));
        let parsed_upload = upload_url
            .as_deref()
            .and_then(|raw| parse_url(raw, "server.upload_url", &mut errors));
        if let (Some(download), Some(upload)) = (&parsed_download, &parsed_upload) {
            let same_host = match (download.host_str(), upload.host_str()) {
                (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
                _ => false,
            };
            if download.scheme() != upload.scheme() || !same_host {
                errors.push(FieldError {
                    field: "server.upload_url".to_owned(),
                    reason: "deve ter o mesmo host e o mesmo esquema de download_url".to_owned(),
                });
            }
        }

        let cloudflare = parsed_download
            .as_ref()
            .and_then(url::Url::host_str)
            .is_some_and(|host| host.eq_ignore_ascii_case("speed.cloudflare.com"));
        let default_download_cap = cloudflare.then_some(CLOUDFLARE_DOWNLOAD_CAP);
        let default_upload_cap = cloudflare.then_some(CLOUDFLARE_UPLOAD_CAP);

        let mode = test.mode.unwrap_or(TestMode::Duration);
        let streams = test.streams.unwrap_or(4);
        let duration = test.duration.unwrap_or(Duration::from_secs(10));
        let warmup = test.warmup.unwrap_or(Duration::from_secs(1));
        let request_bytes = test.request_bytes.unwrap_or(DEFAULT_REQUEST_BYTES);
        let download_bytes = test.download_bytes.unwrap_or(DEFAULT_DOWNLOAD_BYTES);
        let upload_bytes = test.upload_bytes.unwrap_or(DEFAULT_UPLOAD_BYTES);
        let sample_interval = test.sample_interval.unwrap_or(Duration::from_millis(100));
        let max_download_bytes = test.max_download_bytes.or(default_download_cap);
        let max_upload_bytes = test.max_upload_bytes.or(default_upload_cap);
        let latency_target = server
            .latency_target
            .clone()
            .unwrap_or_else(|| "auto".to_owned());
        let timeout = general.timeout.unwrap_or(Duration::from_secs(5));
        let log_level = general.log_level.unwrap_or_else(|| "info".to_owned());
        let monitor_interval = monitor.interval.unwrap_or(Duration::from_secs(300));
        let monitor_history = monitor
            .history
            .unwrap_or_else(|| "netscope-history.jsonl".to_owned());
        let probe_duration = monitor.probe_duration.unwrap_or(Duration::from_secs(3));
        let probe_bytes = match monitor.probe_bytes {
            None => Some(DEFAULT_PROBE_BYTES),
            Some(ProbeBytes::Unlimited) => None,
            Some(ProbeBytes::Bytes(bytes)) => Some(bytes),
        };
        let latency_samples = monitor.latency_samples.unwrap_or(30);
        let bench_runs = bench.runs.unwrap_or(10);
        let bench_protocols = bench
            .protocols
            .unwrap_or_else(|| vec![BenchProtocol::Http1]);
        let bench_streams = bench.streams.unwrap_or_else(|| vec![1, 2, 4, 8]);

        validate_general(&timeout, &log_level, &mut errors);
        validate_monitor(
            &MonitorValidation {
                interval: monitor_interval,
                probe_duration,
                probe_bytes,
                latency_samples,
                sample_interval,
            },
            &mut errors,
        );
        validate_bench(bench_runs, &bench_protocols, &bench_streams, &mut errors);
        validate_test(
            &TestValidation {
                mode,
                streams,
                duration,
                warmup,
                request_bytes,
                download_bytes,
                upload_bytes,
                sample_interval,
                max_download_bytes,
                max_upload_bytes,
            },
            cloudflare,
            &mut errors,
        );
        let download_host_is_ip = parsed_download
            .as_ref()
            .and_then(url::Url::host)
            .is_some_and(|host| matches!(host, url::Host::Ipv4(_) | url::Host::Ipv6(_)));
        validate_targets(
            &TargetValidation {
                latency_target: &latency_target,
                tcp_target: diagnostics.tcp_target.as_deref(),
                udp: diagnostics.udp.unwrap_or(false),
                udp_target: diagnostics.udp_target.as_deref(),
                dns_server: server.dns_server.as_deref(),
                sni: server.sni.as_deref(),
                download_scheme: parsed_download.as_ref().map(url::Url::scheme),
                download_host_is_ip,
            },
            &mut errors,
        );

        if !errors.is_empty() {
            return Err(ConfigError::Invalid { errors });
        }
        let (Some(download_url), Some(upload_url)) = (download_url, upload_url) else {
            return Err(ConfigError::Invalid { errors });
        };

        Ok(Self {
            general: GeneralConfig {
                timeout,
                log_level,
                output: general.output.unwrap_or(OutputFormat::Human),
                color: general.color.unwrap_or(ColorChoice::Auto),
                ip_family: general.ip_family.unwrap_or(IpFamily::Auto),
            },
            server: ServerConfig {
                preset,
                download_url,
                upload_url,
                latency_target,
                dns_server: server.dns_server,
                sni: server.sni,
            },
            test: TestConfig {
                mode,
                protocol: test.protocol.unwrap_or(ProtocolSelection::Auto),
                streams,
                duration,
                warmup,
                request_bytes,
                download_bytes,
                upload_bytes,
                sample_interval,
                max_download_bytes,
                max_upload_bytes,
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
                interval: monitor_interval,
                count: monitor.count.unwrap_or(0),
                history: monitor_history,
                probe_duration,
                probe_bytes,
                latency_samples,
                min_download: monitor.min_download,
                max_latency: monitor.max_latency,
                max_loss: monitor.max_loss,
            },
            bench: BenchConfig {
                runs: bench_runs,
                protocols: bench_protocols,
                streams: bench_streams,
            },
        })
    }
}

fn parse_url(raw: &str, field: &str, errors: &mut Vec<FieldError>) -> Option<url::Url> {
    match url::Url::parse(raw) {
        Ok(parsed) => {
            if !matches!(parsed.scheme(), "http" | "https") {
                errors.push(FieldError {
                    field: field.to_owned(),
                    reason: "deve usar http:// ou https://".to_owned(),
                });
            }
            if parsed.host_str().is_none() {
                errors.push(FieldError {
                    field: field.to_owned(),
                    reason: "URL sem host".to_owned(),
                });
            }
            if !parsed.username().is_empty() || parsed.password().is_some() {
                errors.push(FieldError {
                    field: field.to_owned(),
                    reason: "URL não pode conter credenciais".to_owned(),
                });
            }
            Some(parsed)
        }
        Err(error) => {
            errors.push(FieldError {
                field: field.to_owned(),
                reason: format!("URL inválida: {error}"),
            });
            None
        }
    }
}

fn validate_general(timeout: &Duration, log_level: &str, errors: &mut Vec<FieldError>) {
    if timeout.is_zero() {
        errors.push(FieldError {
            field: "general.timeout".to_owned(),
            reason: "deve ser maior que zero".to_owned(),
        });
    }
    if !matches!(log_level, "trace" | "debug" | "info" | "warn" | "error") {
        errors.push(FieldError {
            field: "general.log_level".to_owned(),
            reason: "deve ser trace, debug, info, warn ou error".to_owned(),
        });
    }
}

struct MonitorValidation {
    interval: Duration,
    probe_duration: Duration,
    probe_bytes: Option<ByteCount>,
    latency_samples: u32,
    sample_interval: Duration,
}

fn validate_monitor(monitor: &MonitorValidation, errors: &mut Vec<FieldError>) {
    if monitor.interval.is_zero() {
        errors.push(FieldError {
            field: "monitor.interval".to_owned(),
            reason: "deve ser maior que zero".to_owned(),
        });
    }
    if !(Duration::from_secs(1)..=Duration::from_secs(60)).contains(&monitor.probe_duration) {
        errors.push(FieldError {
            field: "monitor.probe_duration".to_owned(),
            reason: "deve ficar entre 1s e 60s".to_owned(),
        });
    }
    if monitor.probe_bytes.is_some_and(|bytes| bytes.get() == 0) {
        errors.push(FieldError {
            field: "monitor.probe_bytes".to_owned(),
            reason: "deve ser maior que zero ou \"none\"".to_owned(),
        });
    }
    if monitor.latency_samples < 10 {
        errors.push(FieldError {
            field: "monitor.latency_samples".to_owned(),
            reason: "deve ser no mínimo 10".to_owned(),
        });
    }
    if monitor.sample_interval > monitor.probe_duration {
        errors.push(FieldError {
            field: "test.sample_interval".to_owned(),
            reason: "não pode exceder monitor.probe_duration".to_owned(),
        });
    }
}

fn validate_bench(
    runs: u32,
    protocols: &[BenchProtocol],
    streams: &[u8],
    errors: &mut Vec<FieldError>,
) {
    if runs == 0 {
        errors.push(FieldError {
            field: "bench.runs".to_owned(),
            reason: "deve ser no mínimo 1".to_owned(),
        });
    }

    let mut unique = std::collections::HashSet::new();
    if protocols.is_empty() {
        errors.push(FieldError {
            field: "bench.protocols".to_owned(),
            reason: "não pode ser vazia".to_owned(),
        });
    } else if !protocols.iter().all(|protocol| unique.insert(*protocol)) {
        errors.push(FieldError {
            field: "bench.protocols".to_owned(),
            reason: "não pode conter duplicatas".to_owned(),
        });
    }

    let valid_chain = !streams.is_empty()
        && (1..=64).contains(&streams[0])
        && streams
            .windows(2)
            .all(|pair| pair[0].checked_mul(2) == Some(pair[1]) && pair[1] <= 64);
    if !valid_chain {
        errors.push(FieldError {
            field: "bench.streams".to_owned(),
            reason: "deve ser uma cadeia de dobramento entre 1 e 64".to_owned(),
        });
    }
}

/// Features de protocolo compiladas, consultadas pela CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProtocolFeatures {
    /// HTTP/2 disponível.
    pub http2: bool,
    /// QUIC/HTTP3 disponível.
    pub quic: bool,
}

/// Protocolos padrão do bench conforme a feature HTTP/2.
#[must_use]
pub fn default_bench_protocols(http2: bool) -> Vec<BenchProtocol> {
    if http2 {
        vec![BenchProtocol::Http1, BenchProtocol::Http2]
    } else {
        vec![BenchProtocol::Http1]
    }
}

/// Valida protocolos explícitos contra as features compiladas.
#[must_use]
pub fn validate_protocol_features(config: &Config, features: ProtocolFeatures) -> Vec<FieldError> {
    let mut errors = Vec::new();
    let test_ok = match config.test.protocol {
        ProtocolSelection::Auto | ProtocolSelection::Http1 => true,
        ProtocolSelection::Http2 => features.http2,
        ProtocolSelection::Http3 => features.quic,
    };
    if !test_ok {
        errors.push(FieldError {
            field: "test.protocol".to_owned(),
            reason: "protocolo indisponível nesta build".to_owned(),
        });
    }
    let bench_ok = config
        .bench
        .protocols
        .iter()
        .all(|protocol| match protocol {
            BenchProtocol::Http1 => true,
            BenchProtocol::Http2 => features.http2,
            BenchProtocol::Http3 => features.quic,
        });
    if !bench_ok {
        errors.push(FieldError {
            field: "bench.protocols".to_owned(),
            reason: "contém protocolo indisponível nesta build".to_owned(),
        });
    }
    errors
}

struct TestValidation {
    mode: TestMode,
    streams: u8,
    duration: Duration,
    warmup: Duration,
    request_bytes: ByteCount,
    download_bytes: ByteCount,
    upload_bytes: ByteCount,
    sample_interval: Duration,
    max_download_bytes: Option<ByteCount>,
    max_upload_bytes: Option<ByteCount>,
}

fn validate_test(test: &TestValidation, cloudflare: bool, errors: &mut Vec<FieldError>) {
    if !(MIN_DURATION..=MAX_DURATION).contains(&test.duration) {
        errors.push(FieldError {
            field: "test.duration".to_owned(),
            reason: "deve ficar entre 1s e 300s".to_owned(),
        });
    }
    if test.warmup > test.duration / 2 {
        let mut reason = format!(
            "warmup de {:?} excede o limite de {:?} (test.duration / 2)",
            test.warmup,
            test.duration / 2
        );
        if test.mode == TestMode::Bytes {
            reason.push_str("; no modo bytes, test.duration é apenas teto de segurança");
        }
        errors.push(FieldError {
            field: "test.warmup".to_owned(),
            reason,
        });
    }
    if !(MIN_SAMPLE_INTERVAL..=MAX_SAMPLE_INTERVAL).contains(&test.sample_interval) {
        errors.push(FieldError {
            field: "test.sample_interval".to_owned(),
            reason: "deve ficar entre 100ms e 1s".to_owned(),
        });
    } else if test.sample_interval > test.duration {
        errors.push(FieldError {
            field: "test.sample_interval".to_owned(),
            reason: "não pode exceder test.duration".to_owned(),
        });
    }
    if !(1..=64).contains(&test.streams) {
        errors.push(FieldError {
            field: "test.streams".to_owned(),
            reason: "deve ficar entre 1 e 64".to_owned(),
        });
    }
    if !(MIN_REQUEST_BYTES..=MAX_REQUEST_BYTES).contains(&test.request_bytes) {
        errors.push(FieldError {
            field: "test.request_bytes".to_owned(),
            reason: "deve ficar entre 1MB e 1GB".to_owned(),
        });
    }

    if let Some(cap) = test.max_download_bytes {
        validate_cap(
            cap,
            cloudflare,
            MAX_CLOUDFLARE_DOWNLOAD_CAP,
            "test.max_download_bytes",
            errors,
        );
    }
    if let Some(cap) = test.max_upload_bytes {
        validate_cap(
            cap,
            cloudflare,
            MAX_CLOUDFLARE_UPLOAD_CAP,
            "test.max_upload_bytes",
            errors,
        );
    }

    if test.mode == TestMode::Bytes {
        validate_byte_target(
            test.download_bytes,
            test.max_download_bytes,
            "test.download_bytes",
            errors,
        );
        validate_byte_target(
            test.upload_bytes,
            test.max_upload_bytes,
            "test.upload_bytes",
            errors,
        );
    }
}

fn validate_cap(
    cap: ByteCount,
    cloudflare: bool,
    limit: ByteCount,
    field: &str,
    errors: &mut Vec<FieldError>,
) {
    if cap.get() == 0 {
        errors.push(FieldError {
            field: field.to_owned(),
            reason: "deve ser maior que zero".to_owned(),
        });
    } else if cloudflare && cap > limit {
        errors.push(FieldError {
            field: field.to_owned(),
            reason: format!("excede o teto público de {} bytes", limit.get()),
        });
    }
}

fn validate_byte_target(
    target: ByteCount,
    cap: Option<ByteCount>,
    field: &str,
    errors: &mut Vec<FieldError>,
) {
    if target.get() == 0 {
        errors.push(FieldError {
            field: field.to_owned(),
            reason: "deve ser maior que zero no modo bytes".to_owned(),
        });
    } else if let Some(cap) = cap
        && target > cap
    {
        errors.push(FieldError {
            field: field.to_owned(),
            reason: "não pode exceder o cap correspondente".to_owned(),
        });
    }
}

struct TargetValidation<'a> {
    latency_target: &'a str,
    tcp_target: Option<&'a str>,
    udp: bool,
    udp_target: Option<&'a str>,
    dns_server: Option<&'a str>,
    sni: Option<&'a str>,
    download_scheme: Option<&'a str>,
    download_host_is_ip: bool,
}

fn validate_targets(targets: &TargetValidation<'_>, errors: &mut Vec<FieldError>) {
    if targets.latency_target != "auto"
        && let Err(error) = parse_host_port(targets.latency_target)
    {
        errors.push(FieldError {
            field: "server.latency_target".to_owned(),
            reason: error.to_string(),
        });
    }
    if let Some(raw) = targets.tcp_target
        && let Err(error) = parse_host_port(raw)
    {
        errors.push(FieldError {
            field: "diagnostics.tcp_target".to_owned(),
            reason: error.to_string(),
        });
    }
    if targets.udp && targets.udp_target.is_none() {
        errors.push(FieldError {
            field: "diagnostics.udp_target".to_owned(),
            reason: "obrigatório quando diagnostics.udp = true".to_owned(),
        });
    }
    if let Some(raw) = targets.udp_target {
        match parse_host_port(raw) {
            Ok(target) if target.port.is_none() => errors.push(FieldError {
                field: "diagnostics.udp_target".to_owned(),
                reason: "exige porta explícita".to_owned(),
            }),
            Ok(_) => {}
            Err(error) => errors.push(FieldError {
                field: "diagnostics.udp_target".to_owned(),
                reason: error.to_string(),
            }),
        }
    }
    if let Some(raw) = targets.dns_server
        && let Err(error) = parse_host_port(raw)
    {
        errors.push(FieldError {
            field: "server.dns_server".to_owned(),
            reason: error.to_string(),
        });
    }
    if let Some(sni) = targets.sni {
        if targets.download_scheme == Some("http") {
            errors.push(FieldError {
                field: "server.sni".to_owned(),
                reason: "não pode ser definido com download_url em http://".to_owned(),
            });
        } else if targets.download_host_is_ip {
            errors.push(FieldError {
                field: "server.sni".to_owned(),
                reason: "não pode ser definido com download_url em IP".to_owned(),
            });
        }
        if !is_hostname(sni) {
            errors.push(FieldError {
                field: "server.sni".to_owned(),
                reason: "deve ser um hostname sem esquema, porta ou IP".to_owned(),
            });
        }
    }
}
