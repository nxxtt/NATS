//! Erros de configuração e de execução.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

use crate::phase::Phase;
use crate::units::ByteCount;

/// Erro ao carregar ou validar a configuração.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Falha de leitura do arquivo de configuração.
    #[error("falha ao ler {}: {source}", path.display())]
    Io {
        /// Caminho do arquivo que não pôde ser lido.
        path: PathBuf,
        /// Erro de I/O original.
        #[source]
        source: io::Error,
    },
    /// Falha de sintaxe ou de tipo no TOML.
    #[error("TOML inválido em {}: {source}", path.display())]
    Parse {
        /// Caminho do arquivo com TOML inválido.
        path: PathBuf,
        /// Erro de desserialização do TOML.
        #[source]
        source: toml::de::Error,
    },
    /// Falha de validação semântica, com um ou mais campos inválidos.
    #[error("configuração inválida: {errors:?}")]
    Invalid {
        /// Lista de campos inválidos encontrados.
        errors: Vec<FieldError>,
    },
}

/// Um campo de configuração inválido e o motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    /// Caminho pontuado do campo, por exemplo `test.warmup`.
    pub field: String,
    /// Motivo legível da invalidade.
    pub reason: String,
}

impl std::fmt::Display for FieldError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.reason)
    }
}

/// Erro de uma sonda individual durante um teste.
#[derive(Debug, Error)]
pub enum ProbeError {
    /// A fase excedeu o tempo limite.
    #[error("timeout na fase {phase:?}")]
    Timeout {
        /// Fase que excedeu o tempo limite.
        phase: Phase,
    },
    /// Falha de resolução DNS.
    #[error("DNS falhou: {0}")]
    Dns(String),
    /// Falha ao estabelecer conexão TCP.
    #[error("conexão TCP falhou: {0}")]
    Connect(String),
    /// Falha no handshake TLS.
    #[error("handshake TLS falhou: {0}")]
    Tls(String),
    /// O servidor respondeu com um status HTTP inesperado.
    #[error("HTTP retornou status {0}")]
    HttpStatus(u16),
    /// O servidor limitou a taxa de requisições.
    #[error("servidor limitou a taxa (status {status}, retry-after {retry_after:?})")]
    RateLimited {
        /// Status HTTP retornado pelo servidor.
        status: u16,
        /// Tempo sugerido até a próxima tentativa.
        retry_after: Option<Duration>,
    },
    /// A resposta terminou antes do total esperado.
    #[error(
        "resposta truncada: esperado {} bytes, recebido {} bytes",
        expected.get(),
        received.get()
    )]
    Truncated {
        /// Total de bytes esperado.
        expected: ByteCount,
        /// Total de bytes efetivamente recebido.
        received: ByteCount,
    },
    /// O sistema operacional negou a permissão necessária.
    #[error("permissão negada para {0}")]
    PermissionDenied(&'static str),
    /// A operação foi cancelada.
    #[error("operação cancelada")]
    Cancelled,
    /// O recurso ou protocolo não é suportado por esta build.
    #[error("protocolo não suportado nesta build: {0}")]
    Unsupported(&'static str),
}

/// Erro que encerra a execução completa de um teste.
#[derive(Debug, Error)]
pub enum RunError {
    /// O recurso ou protocolo não é suportado por esta build.
    #[error("protocolo não suportado nesta build: {0}")]
    Unsupported(&'static str),
    /// Falha de I/O não classificada.
    #[error("falha de I/O: {0}")]
    Io(#[from] io::Error),
    /// Falha interna inesperada.
    #[error("erro interno: {0}")]
    Internal(String),
}
