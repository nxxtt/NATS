//! Fases, modos e estados do ciclo de um teste.

use serde::{Deserialize, Serialize};

/// Fase de execução de um teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Resolução DNS do alvo.
    ResolveDns,
    /// Conexão TCP.
    TcpConnect,
    /// Handshake TLS.
    TlsHandshake,
    /// Handshake QUIC.
    QuicHandshake,
    /// Espera pelo primeiro byte de uma resposta HTTP.
    Ttfb,
    /// Medição com ICMP.
    Icmp,
    /// Medição com echo UDP.
    UdpEcho,
    /// Latência ociosa.
    IdleLatency,
    /// Aquecimento do download.
    DownloadWarmup,
    /// Download medido.
    Download,
    /// Aquecimento do upload.
    UploadWarmup,
    /// Upload medido.
    Upload,
    /// Latência sob carga.
    LoadedLatency,
    /// Diagnósticos adicionais.
    Diagnostics,
    /// Teste concluído.
    Done,
}

/// Modo de término de um teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestMode {
    /// Duração fixa.
    Duration,
    /// Quantidade de bytes fixa.
    Bytes,
}

/// Motivo pelo qual uma fase ou fluxo terminou.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminationReason {
    /// A duração configurada terminou.
    DurationElapsed,
    /// O alvo de bytes foi alcançado.
    ByteTargetReached,
    /// O limite de bytes foi alcançado.
    ByteCapReached,
    /// O servidor encerrou a resposta.
    ServerEnded,
    /// Ocorreu um erro.
    Error,
    /// A execução foi cancelada.
    Cancelled,
}

/// Estado final de um relatório.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportStatus {
    /// Todas as fases críticas produziram dados.
    Complete,
    /// Houve dados úteis, mas alguma fase crítica falhou.
    Partial,
    /// Nenhuma fase crítica produziu dados.
    Failed,
    /// A execução foi cancelada.
    Cancelled,
}

/// Confiança nos resultados de qualidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Confiança alta.
    High,
    /// Confiança média.
    Medium,
    /// Confiança baixa.
    Low,
}

/// Direção de uma medição de throughput.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Download.
    Download,
    /// Upload.
    Upload,
}
