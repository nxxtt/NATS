//! Esquema serializável dos relatórios de execução, diagnóstico, benchmark e monitor.
//!
//! Nomes de campos e chaves são o contrato JSON da versão 1 do esquema; nomes
//! repetidos em relação ao módulo são intencionais.
#![allow(clippy::module_name_repetitions)]

use std::net::IpAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::phase::{Confidence, Direction, Phase, ReportStatus, TerminationReason, TestMode};
use crate::sample::SampleSeries;
use crate::units::{
    BitsPerSecond, ByteCount, Cv, Efficiency, MeasurementMethod, OverheadRatio, Percent,
    ProtocolInfo, ProtocolSelection, Ratio, SignedMillis, StreamId, TestId,
};

/// Versão do esquema JSON dos relatórios.
pub const SCHEMA_VERSION: u16 = 1;

/// Intervalo de confiança de um estimador.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interval<T> {
    /// Limite inferior do intervalo.
    pub lower: T,
    /// Limite superior do intervalo.
    pub upper: T,
    /// Nível de confiança do intervalo.
    pub level: Percent,
}

/// Relatório de uma execução de teste de velocidade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    /// Versão do esquema JSON.
    pub schema_version: u16,
    /// Identificador único da execução.
    pub test_id: TestId,
    /// Instante de início da execução.
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// Alvo efetivamente usado.
    pub target: TargetSummary,
    /// Protocolo negociado, quando houve medição.
    pub protocol: Option<ProtocolInfo>,
    /// Modo de medição.
    pub mode: TestMode,
    /// Situação geral do relatório.
    pub status: ReportStatus,
    /// Resultados de throughput.
    pub throughput: Option<ThroughputReport>,
    /// Resultados de latência.
    pub latency: Option<LatencySeriesReport>,
    /// Diagnósticos de rede.
    pub diagnostics: Option<DiagnosticsReport>,
    /// Características do tráfego.
    pub traffic: Option<TrafficReport>,
    /// Resultados de bufferbloat.
    pub bufferbloat: Option<BufferbloatReport>,
    /// Avaliação de qualidade e limitações.
    pub quality: QualityReport,
    /// Erros ocorridos durante a execução.
    pub errors: Vec<PhaseError>,
    /// Avisos emitidos durante a execução.
    pub warnings: Vec<Warning>,
    /// Amostras coletadas, quando solicitadas.
    pub samples: Option<SampleSeries>,
}

/// Especificação do alvo de uma execução.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetSpec {
    /// Preset aplicado, quando houver.
    pub preset: Option<String>,
    /// Rótulo humano do servidor.
    pub server: String,
    /// URL de download configurada (modelo, com `{bytes}` opcional).
    pub download_url: String,
    /// URL de upload configurada.
    pub upload_url: String,
    /// Alvo de latência configurado (`auto` ou `host[:porta]`).
    pub latency_target: String,
    /// SNI efetivo, quando houver.
    pub sni: Option<String>,
    /// Resolvedor DNS configurado, quando houver.
    pub dns_server: Option<String>,
}

/// Alvo efetivo de uma execução, achatado no JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetSummary {
    /// Especificação do alvo.
    #[serde(flatten)]
    pub spec: TargetSpec,
    /// Primeira URL de download resolvida, quando houve download.
    pub download_url_resolved: Option<String>,
}

/// Resultados de throughput por direção.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThroughputReport {
    /// Resultados de download.
    pub download: Option<DirectionReport>,
    /// Resultados de upload.
    pub upload: Option<DirectionReport>,
}

/// Resultados agregados de uma direção.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectionReport {
    /// Duração solicitada para a janela medida.
    #[serde(with = "crate::serialize::duration_ms")]
    pub requested_duration: Duration,
    /// Duração efetiva da janela medida.
    #[serde(with = "crate::serialize::duration_ms")]
    pub effective_duration: Duration,
    /// Bytes de payload transferidos na janela medida.
    pub bytes: ByteCount,
    /// Bytes de aplicação transferidos, quando conhecidos.
    pub application_bytes: Option<ByteCount>,
    /// Bytes de transporte transferidos.
    pub transport_bytes: ByteCount,
    /// Bytes de payload transferidos no aquecimento.
    pub warmup_bytes: ByteCount,
    /// Taxas calculadas para a direção.
    pub rates: TransferRates,
    /// Protocolo negociado.
    pub protocol: Option<ProtocolInfo>,
    /// Taxa de regime estacionário, quando calculável.
    pub steady_state: Option<BitsPerSecond>,
    /// Pico de taxa observado.
    pub peak: Option<BitsPerSecond>,
    /// Duração do ramp-up.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub ramp_up: Option<Duration>,
    /// Variabilidade das amostras.
    pub variability: Option<ThroughputVariability>,
    /// Resultados por stream.
    pub streams: Vec<StreamReport>,
    /// Índice de Jain entre streams.
    pub fairness: Option<Ratio>,
    /// Motivo do encerramento da direção.
    pub termination: TerminationReason,
    /// Número de requisições concluídas.
    pub requests: u32,
    /// Número de reconexões.
    pub reconnects: u32,
    /// Bytes confirmados pelo servidor.
    pub server_confirmed_bytes: Option<ByteCount>,
}

/// Taxas de transferência de uma direção.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TransferRates {
    /// Goodput de payload.
    pub payload_goodput: BitsPerSecond,
    /// Throughput de aplicação, quando conhecido.
    pub application: Option<BitsPerSecond>,
    /// Throughput de transporte considerando o payload.
    pub transport_payload: BitsPerSecond,
}

/// Variabilidade das amostras de throughput.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThroughputVariability {
    /// Número de amostras válidas.
    pub n: u32,
    /// Menor amostra.
    pub min: BitsPerSecond,
    /// Maior amostra.
    pub max: BitsPerSecond,
    /// Percentil 10.
    pub p10: BitsPerSecond,
    /// Percentil 90.
    pub p90: BitsPerSecond,
    /// Coeficiente de variação.
    pub cv: Cv,
    /// Amostras descartadas.
    pub discarded_samples: u64,
    /// Intervalo de confiança de 95% da média.
    pub ci95: Option<Interval<BitsPerSecond>>,
    /// Motivo de ausência do intervalo.
    pub ci_reason: Option<String>,
}

/// Resultados de um stream individual.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamReport {
    /// Identificador do stream.
    pub stream_id: StreamId,
    /// Protocolo negociado pelo stream.
    pub negotiated: Option<ProtocolInfo>,
    /// Bytes de payload transferidos.
    pub bytes: ByteCount,
    /// Bytes de aplicação transferidos, quando conhecidos.
    pub application_bytes: Option<ByteCount>,
    /// Bytes de transporte transferidos.
    pub transport_bytes: ByteCount,
    /// Duração efetiva do stream.
    #[serde(with = "crate::serialize::duration_ms")]
    pub effective_duration: Duration,
    /// Taxas do stream.
    pub rates: TransferRates,
    /// Estatísticas de TTFB do stream.
    pub ttfb: Option<PhaseStats>,
    /// Sinais de resposta HTTP observados.
    pub signals: Option<ResponseSignals>,
    /// Número de requisições concluídas.
    pub requests: u32,
    /// Número de reconexões.
    pub reconnects: u32,
    /// Motivo do encerramento do stream.
    pub termination: TerminationReason,
    /// Erro que encerrou o stream, quando houver.
    pub error: Option<PhaseError>,
}

/// Sinais de resposta HTTP relevantes para interpretar a medição.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseSignals {
    /// Cabeçalho `Age`.
    pub age: Option<u64>,
    /// Cabeçalho `CF-Cache-Status` ou equivalente.
    pub cache_status: Option<String>,
    /// Codificação de conteúdo da resposta.
    pub content_encoding: Option<String>,
}

/// Resultados de latência por cenário.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencySeriesReport {
    /// Latência ociosa.
    pub idle: Option<LatencyStats>,
    /// Latência sob download.
    pub loaded_down: Option<LatencyStats>,
    /// Latência sob upload.
    pub loaded_up: Option<LatencyStats>,
}

/// Estatísticas de uma série de latência.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyStats {
    /// Método de medição.
    pub method: MeasurementMethod,
    /// Número de tentativas.
    pub sent: u32,
    /// Número de amostras válidas.
    pub n: u32,
    /// Menor RTT.
    #[serde(with = "crate::serialize::duration_ms")]
    pub min: Duration,
    /// RTT mediano.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p50: Duration,
    /// Percentil 90 do RTT.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p90: Duration,
    /// Percentil 95 do RTT.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p95: Duration,
    /// Percentil 99 do RTT.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p99: Duration,
    /// Maior RTT.
    #[serde(with = "crate::serialize::duration_ms")]
    pub max: Duration,
    /// MAD usado como jitter.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub jitter_mad: Option<Duration>,
    /// Perda observada.
    pub loss: Option<Percent>,
    /// Intervalo de confiança da perda.
    pub loss_ci: Option<Interval<Percent>>,
    /// Motivo de ausência do intervalo de perda.
    pub loss_ci_reason: Option<String>,
    /// Intervalos de confiança dos percentis.
    pub ci95: Option<LatencyCi>,
    /// Motivo de ausência dos intervalos.
    pub ci_reason: Option<String>,
}

/// Intervalos de confiança dos percentis de latência.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyCi {
    /// Intervalo do p50.
    #[serde(with = "interval_duration_ms")]
    pub p50: Interval<Duration>,
    /// Intervalo do p95.
    #[serde(with = "interval_duration_ms")]
    pub p95: Interval<Duration>,
    /// Intervalo do p99.
    #[serde(with = "interval_duration_ms")]
    pub p99: Interval<Duration>,
}

/// Resultados de bufferbloat por direção.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BufferbloatReport {
    /// Bufferbloat no download.
    pub download: Option<BufferbloatDirection>,
    /// Bufferbloat no upload.
    pub upload: Option<BufferbloatDirection>,
}

/// Bufferbloat observado em uma direção.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BufferbloatDirection {
    /// Latência ociosa de referência.
    pub idle: Option<LatencyStats>,
    /// Latência sob carga.
    pub loaded: Option<LatencyStats>,
    /// Variação do p50.
    pub delta_p50: Option<SignedMillis>,
    /// Variação do p95.
    pub delta_p95: Option<SignedMillis>,
    /// Variação do p99.
    pub delta_p99: Option<SignedMillis>,
    /// Nota de bufferbloat.
    pub grade: Option<BufferbloatGrade>,
    /// Situação do cálculo.
    pub status: BufferbloatStatus,
    /// Indica cauda de latência anormal.
    pub tail_warning: bool,
    /// Tempo em que a carga saturou o link.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub saturated_for: Option<Duration>,
    /// Fração de carga aplicada.
    pub load_fraction: Option<Ratio>,
    /// Observações adicionais.
    pub notes: Vec<String>,
}

/// Nota de bufferbloat.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum BufferbloatGrade {
    /// Melhor nota.
    A,
    /// Boa nota.
    B,
    /// Nota intermediária.
    C,
    /// Nota ruim.
    D,
    /// Pior nota.
    F,
}

/// Situação do cálculo de bufferbloat.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BufferbloatStatus {
    /// Cálculo válido.
    Valid,
    /// Dados insuficientes para concluir.
    Inconclusive,
}

/// Avaliação de qualidade do relatório.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityReport {
    /// Confiança geral nos resultados.
    pub confidence: Confidence,
    /// Limitações detectadas.
    pub limitations: Vec<Limitation>,
    /// Observações adicionais.
    pub notes: Vec<String>,
}

/// Limitação detectada na medição.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limitation {
    /// Tipo da limitação.
    pub kind: LimitationKind,
    /// Severidade da limitação.
    pub severity: Severity,
    /// Detalhe legível.
    pub detail: String,
}

/// Tipo de limitação.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitationKind {
    /// Limite imposto pelo servidor.
    RateLimited,
    /// Erro do servidor.
    ServerError,
    /// Resposta truncada.
    Truncated,
    /// TTFB lento.
    SlowTtfb,
    /// Stream estabilizou abaixo do esperado.
    StreamPlateau,
    /// Resposta vinda de cache/CDN.
    CacheCdn,
    /// Codificação inesperada.
    UnexpectedEncoding,
    /// Carga insuficiente para saturar o link.
    Underload,
    /// Medição curta demais.
    ShortMeasurement,
    /// Teto de bytes atingido.
    ByteCapReached,
    /// Poucas amostras.
    FewSamples,
    /// Métodos de medição misturados.
    MixedMethods,
    /// Amostras descartadas.
    DiscardedSamples,
    /// ICMP indisponível.
    IcmpUnavailable,
    /// pcap indisponível.
    PcapUnavailable,
    /// Captura pcap incompleta.
    PcapIncomplete,
    /// Corpo vazio.
    EmptyBody,
}

/// Severidade de uma limitação.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Informativa.
    Info,
    /// Atenção.
    Warning,
    /// Grave.
    Severe,
}

/// Erro de uma fase de medição.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseError {
    /// Fase em que o erro ocorreu.
    pub phase: Phase,
    /// Stream afetado, quando aplicável.
    pub stream: Option<StreamId>,
    /// Categoria do erro.
    pub kind: ErrorKind,
    /// Mensagem legível.
    pub message: String,
}

/// Categoria de erro de fase.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Tempo esgotado.
    Timeout,
    /// Falha de DNS.
    Dns,
    /// Falha de conexão.
    Connect,
    /// Falha de TLS.
    Tls,
    /// Status HTTP inesperado.
    HttpStatus,
    /// Limite de taxa do servidor.
    RateLimited,
    /// Resposta truncada.
    Truncated,
    /// Falha de decodificação.
    Decode,
    /// Permissão negada.
    PermissionDenied,
    /// Operação cancelada.
    Cancelled,
    /// Recurso não suportado.
    Unsupported,
    /// Outra falha.
    Other,
}

/// Aviso emitido durante uma execução.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Warning {
    /// Código do aviso.
    pub code: WarningCode,
    /// Mensagem legível.
    pub message: String,
}

/// Código de aviso.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    /// Suspeita de limite do servidor.
    ServerLimitSuspected,
    /// Medição curta.
    ShortMeasurement,
    /// Poucas amostras.
    FewSamples,
    /// Métodos misturados.
    MixedMethods,
    /// Amostras descartadas.
    DiscardedSamples,
    /// ICMP substituído por TCP.
    IcmpFallback,
    /// pcap indisponível.
    PcapUnavailable,
    /// Teto de bytes atingido.
    ByteCapReached,
    /// SNI diverge do host.
    SniMismatch,
    /// TLS pulado.
    TlsSkipped,
    /// Payload vazio.
    EmptyPayload,
    /// Respostas DNS discordantes.
    DnsInconsistentRcode,
}

/// Relatório de diagnósticos de rede.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsReport {
    /// Versão do esquema JSON.
    pub schema_version: u16,
    /// Instante de início do diagnóstico.
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// Alvo usado.
    pub target: TargetSummary,
    /// Situação do diagnóstico.
    pub status: ReportStatus,
    /// Diagnóstico de DNS.
    pub dns: Option<DnsDiagnostics>,
    /// Diagnóstico de conexão TCP.
    pub tcp: Option<PhaseDiagnostics>,
    /// Diagnóstico de TLS.
    pub tls: Option<TlsDiagnostics>,
    /// Diagnóstico de TTFB.
    pub ttfb: Option<PhaseDiagnostics>,
    /// Diagnóstico de ICMP.
    pub icmp: Option<LatencyStats>,
    /// Diagnóstico de eco UDP.
    pub udp: Option<LatencyStats>,
    /// Alvo TCP usado.
    pub tcp_target: Option<String>,
    /// Alvo UDP usado.
    pub udp_target: Option<String>,
    /// Saltos de traceroute.
    pub traceroute: Option<Vec<TracerouteHop>>,
    /// Erros do diagnóstico.
    pub errors: Vec<PhaseError>,
    /// Avisos do diagnóstico.
    pub warnings: Vec<Warning>,
}

/// Diagnóstico de uma fase simples.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseDiagnostics {
    /// Método de medição.
    pub method: MeasurementMethod,
    /// Estatísticas da fase.
    pub stats: Option<PhaseStats>,
    /// Código de resposta DNS, quando aplicável.
    pub rcode: Option<DnsRcode>,
    /// Erro da fase, quando houver.
    pub error: Option<PhaseError>,
}

/// Código de resposta DNS.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsRcode {
    /// Resposta sem erro.
    NoError,
    /// Domínio inexistente.
    NxDomain,
    /// Falha do servidor DNS.
    ServFail,
    /// Consulta recusada.
    Refused,
    /// Outro código.
    Other(u16),
}

/// Estatísticas resumidas de uma fase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseStats {
    /// Número de amostras.
    pub n: u32,
    /// Mediana.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p50: Duration,
    /// Percentil 95.
    #[serde(with = "crate::serialize::duration_ms")]
    pub p95: Duration,
}

/// Diagnóstico de DNS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsDiagnostics {
    /// Consulta de registro A.
    pub a: Option<PhaseDiagnostics>,
    /// Consulta de registro AAAA.
    pub aaaa: Option<PhaseDiagnostics>,
    /// Resolvedor usado.
    pub resolver: String,
    /// Resolvedor do sistema, quando comparado.
    pub system_resolver: Option<String>,
    /// Comparação entre resolvedores.
    pub comparison: Option<ResolverComparison>,
}

/// Comparação entre resolvedor configurado e do sistema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolverComparison {
    /// Diagnóstico do resolvedor configurado.
    pub configured: PhaseDiagnostics,
    /// Diagnóstico do resolvedor do sistema.
    pub system: PhaseDiagnostics,
    /// Diferença das medianas.
    pub delta_p50: SignedMillis,
}

/// Diagnóstico de TLS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlsDiagnostics {
    /// Duração do handshake.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub handshake: Option<Duration>,
    /// Versão negociada.
    pub version: Option<String>,
    /// Suíte de cifra negociada.
    pub cipher_suite: Option<String>,
    /// Protocolo ALPN negociado.
    pub alpn: Option<String>,
    /// Resumo do certificado.
    pub certificate: Option<CertificateSummary>,
    /// Erro de TLS, quando houver.
    pub error: Option<PhaseError>,
}

/// Resumo do certificado do servidor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificateSummary {
    /// Nome do sujeito.
    pub subject: String,
    /// Nome do emissor.
    pub issuer: String,
    /// Início da validade.
    #[serde(with = "time::serde::rfc3339")]
    pub not_before: OffsetDateTime,
    /// Fim da validade.
    #[serde(with = "time::serde::rfc3339")]
    pub not_after: OffsetDateTime,
    /// Dias restantes até o vencimento.
    pub days_remaining: i64,
}

/// Salto de traceroute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteHop {
    /// TTL do salto.
    pub ttl: u8,
    /// Endereço respondido.
    pub addr: Option<IpAddr>,
    /// RTTs das sondas.
    #[serde(with = "crate::serialize::duration_vec_ms")]
    pub rtts: Vec<Duration>,
    /// Mediana dos RTTs.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub rtt_median: Option<Duration>,
    /// Sondas enviadas.
    pub sent: u8,
    /// Respostas recebidas.
    pub received: u8,
    /// Perda observada.
    pub loss: Option<Percent>,
}

/// Características do tráfego observado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrafficReport {
    /// Tráfego medido na aplicação.
    pub app: AppTrafficReport,
    /// Tráfego medido por pcap, quando disponível.
    pub pcap: Option<PcapTrafficReport>,
}

/// Tráfego medido no nível da aplicação.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppTrafficReport {
    /// Bytes de payload.
    pub payload_bytes: ByteCount,
    /// Bytes de cabeçalhos, quando conhecidos.
    pub header_bytes: Option<ByteCount>,
    /// Tráfego por fase.
    pub by_phase: Vec<PhaseTraffic>,
    /// Tráfego por stream.
    pub by_stream: Vec<StreamTraffic>,
    /// Número de stalls detectados.
    pub stalls: u32,
    /// Burstiness das amostras.
    pub burstiness: Option<Cv>,
    /// Razão de overhead.
    pub overhead_ratio: Option<OverheadRatio>,
}

/// Tráfego de uma fase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseTraffic {
    /// Fase observada.
    pub phase: Phase,
    /// Bytes de payload.
    pub payload_bytes: ByteCount,
    /// Bytes de cabeçalhos.
    pub header_bytes: Option<ByteCount>,
}

/// Tráfego de um stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamTraffic {
    /// Stream observado.
    pub stream: StreamId,
    /// Bytes de payload.
    pub payload_bytes: ByteCount,
    /// Bytes de cabeçalhos.
    pub header_bytes: Option<ByteCount>,
}

/// Tráfego medido por pcap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PcapTrafficReport {
    /// Bytes no fio.
    pub wire_bytes: ByteCount,
    /// Pacotes observados.
    pub packets: u64,
    /// Retransmissões observadas.
    pub retransmits: u32,
    /// Pacotes fora de ordem.
    pub out_of_order: u32,
    /// ACKs duplicados.
    pub duplicate_acks: u32,
    /// RTT estimado pela captura.
    #[serde(with = "crate::serialize::option_duration_ms")]
    pub rtt: Option<Duration>,
    /// Razão de overhead.
    pub overhead_ratio: Option<OverheadRatio>,
}

/// Resumo do plano de benchmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchPlanSummary {
    /// Modo de medição.
    pub mode: TestMode,
    /// Duração da janela medida.
    #[serde(with = "crate::serialize::duration_ms")]
    pub duration: Duration,
    /// Duração do aquecimento.
    #[serde(with = "crate::serialize::duration_ms")]
    pub warmup: Duration,
    /// Alvo de bytes de download no modo bytes.
    pub download_bytes: Option<ByteCount>,
    /// Alvo de bytes de upload no modo bytes.
    pub upload_bytes: Option<ByteCount>,
    /// Bytes por requisição.
    pub request_bytes: ByteCount,
    /// Intervalo de amostragem.
    #[serde(with = "crate::serialize::duration_ms")]
    pub sample_interval: Duration,
    /// Teto de bytes de download.
    pub max_download_bytes: Option<ByteCount>,
    /// Teto de bytes de upload.
    pub max_upload_bytes: Option<ByteCount>,
}

/// Relatório de benchmark de protocolos e streams.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchReport {
    /// Versão do esquema JSON.
    pub schema_version: u16,
    /// Instante de início do benchmark.
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// Semente usada na intercalação.
    pub seed: u64,
    /// Alvo usado.
    pub target: TargetSummary,
    /// Resumo do plano executado.
    pub plan: BenchPlanSummary,
    /// Situação do benchmark.
    pub status: ReportStatus,
    /// Execuções individuais.
    pub runs: Vec<BenchRun>,
    /// Resumos por combinação.
    pub summary: Vec<BenchSummary>,
}

/// Execução individual de um benchmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchRun {
    /// Identificador da execução.
    pub test_id: TestId,
    /// Protocolo selecionado.
    pub protocol: ProtocolSelection,
    /// Número de streams.
    pub streams: u8,
    /// Resultados de download.
    pub download: Option<DirectionReport>,
    /// Resultados de upload.
    pub upload: Option<DirectionReport>,
    /// Situação da execução.
    pub status: ReportStatus,
    /// Erros da execução.
    pub errors: Vec<PhaseError>,
    /// Avisos da execução.
    pub warnings: Vec<Warning>,
}

/// Resumo agregado de uma combinação de benchmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchSummary {
    /// Protocolo avaliado.
    pub protocol: ProtocolSelection,
    /// Número de streams.
    pub streams: u8,
    /// Direção avaliada.
    pub direction: Direction,
    /// Número de execuções.
    pub n: u32,
    /// Mediana das taxas.
    pub median: BitsPerSecond,
    /// Intervalo interquartil.
    pub iqr: BitsPerSecond,
    /// Menor taxa.
    pub min: BitsPerSecond,
    /// Maior taxa.
    pub max: BitsPerSecond,
    /// Intervalo de confiança de 95% da mediana.
    pub ci95: Option<Interval<BitsPerSecond>>,
    /// Motivo de ausência do intervalo.
    pub ci_reason: Option<String>,
    /// Eficiência de escala.
    pub efficiency: Option<Efficiency>,
    /// Número de pares usados na eficiência.
    pub efficiency_n: u32,
    /// Indica platô de escala.
    pub plateau: Option<bool>,
}

/// Registro de uma execução do monitor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorRecord {
    /// Versão do esquema JSON.
    pub schema_version: u16,
    /// Instante de início da sonda.
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// Alvo usado.
    pub target: TargetSummary,
    /// Protocolo negociado no download.
    pub protocol: Option<ProtocolInfo>,
    /// Parâmetros da sonda.
    pub probe: MonitorProbe,
    /// Situação da sonda.
    pub status: ReportStatus,
    /// Métricas coletadas.
    pub metrics: MonitorMetrics,
    /// Limites violados.
    pub violations: Vec<ThresholdViolation>,
    /// Erros da sonda.
    pub errors: Vec<PhaseError>,
    /// Avisos da sonda.
    pub warnings: Vec<Warning>,
}

/// Parâmetros de uma sonda do monitor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorProbe {
    /// Duração da janela medida.
    #[serde(with = "crate::serialize::duration_ms")]
    pub duration: Duration,
    /// Teto de bytes da sonda; `None` significa sem teto.
    pub bytes: Option<ByteCount>,
    /// Número de amostras de latência.
    pub latency_samples: u32,
    /// Intervalo de amostragem.
    #[serde(with = "crate::serialize::duration_ms")]
    pub sample_interval: Duration,
    /// Número de streams.
    pub streams: u8,
    /// Protocolo selecionado.
    pub protocol: ProtocolSelection,
    /// Bytes por requisição.
    pub request_bytes: ByteCount,
}

/// Métricas coletadas por uma sonda do monitor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorMetrics {
    /// Métricas de DNS.
    pub dns: Option<PhaseStats>,
    /// Métricas de conexão TCP.
    pub tcp: Option<PhaseStats>,
    /// Resultados de download.
    pub download: Option<DirectionReport>,
    /// Estatísticas de latência.
    pub latency: Option<LatencyStats>,
}

/// Métrica comparada com um limite do monitor.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdMetric {
    /// Taxa de download.
    Download,
    /// Latência p95.
    LatencyP95,
    /// Perda.
    Loss,
}

/// Violação de um limite do monitor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThresholdViolation {
    /// Métrica violada.
    pub metric: ThresholdMetric,
    /// Limite configurado.
    pub threshold: String,
    /// Valor observado.
    pub observed: String,
}

/// Serializa `Interval<Duration>` com os limites em milissegundos.
mod interval_duration_ms {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::Duration;

    use crate::serialize::duration_from_millis;
    use crate::units::Percent;

    use super::Interval;

    #[derive(Serialize, Deserialize)]
    struct Repr {
        lower: f64,
        upper: f64,
        level: Percent,
    }

    pub(super) fn serialize<S>(
        interval: &Interval<Duration>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        Repr {
            lower: interval.lower.as_secs_f64() * 1000.0,
            upper: interval.upper.as_secs_f64() * 1000.0,
            level: interval.level,
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Interval<Duration>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = Repr::deserialize(deserializer)?;
        Ok(Interval {
            lower: duration_from_millis(repr.lower).map_err(serde::de::Error::custom)?,
            upper: duration_from_millis(repr.upper).map_err(serde::de::Error::custom)?,
            level: repr.level,
        })
    }
}
