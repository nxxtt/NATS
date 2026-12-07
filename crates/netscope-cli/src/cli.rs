//! Definição da linha de comando e carregamento da configuração.

use std::fmt;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use clap_complete::Shell;
use netscope_core::config::{
    Config, ConfigError, ProtocolFeatures, RawConfig, default_bench_protocols,
};

use crate::commands;

/// Argumentos globais e subcomandos do `netscope`.
#[derive(Debug, Parser)]
#[command(
    name = "netscope",
    version,
    about = "Teste de velocidade e diagnóstico de internet"
)]
pub(crate) struct Cli {
    /// Arquivo de configuração TOML.
    #[arg(long, global = true, value_name = "ARQUIVO")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Valida ou exibe a configuração efetiva.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Gera um script de autocompletar.
    Completion {
        /// Shell de destino.
        shell: Shell,
    },
}

#[derive(Debug, Clone, Copy, Subcommand)]
pub(crate) enum ConfigAction {
    /// Valida a configuração.
    Validate,
    /// Exibe a configuração resolvida em TOML.
    Show,
}

/// Erro de execução da CLI, com o código de saída correspondente.
#[derive(Debug)]
pub(crate) enum CliError {
    /// Configuração ausente, inválida ou indisponível nesta build.
    Config(ConfigError),
    /// Falha inesperada de execução.
    Other(anyhow::Error),
}

impl CliError {
    pub(crate) const fn exit_code(&self) -> u8 {
        match self {
            Self::Config(_) => 2,
            Self::Other(_) => 1,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(ConfigError::Invalid { errors }) => {
                write!(formatter, "configuração inválida:")?;
                for error in errors {
                    write!(formatter, "\n  {error}")?;
                }
                Ok(())
            }
            Self::Config(error) => write!(formatter, "{error}"),
            Self::Other(error) => write!(formatter, "{error:#}"),
        }
    }
}

impl From<ConfigError> for CliError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

impl From<anyhow::Error> for CliError {
    fn from(error: anyhow::Error) -> Self {
        Self::Other(error)
    }
}

/// Executa a CLI e devolve o erro para o `main` traduzir em código de saída.
pub(crate) fn run() -> Result<(), CliError> {
    let cli = Cli::parse();
    match cli.command {
        Command::Config { action } => commands::config::run(cli.config.as_deref(), action),
        Command::Completion { shell } => {
            commands::completion::run(shell);
            Ok(())
        }
    }
}

/// Features de protocolo disponíveis nesta build.
pub(crate) const fn features() -> ProtocolFeatures {
    ProtocolFeatures {
        http2: cfg!(feature = "http2"),
        quic: cfg!(feature = "quic"),
    }
}

/// Carrega `--config`, depois `./netscope.toml`, senão os padrões.
pub(crate) fn load(config: Option<&Path>) -> Result<Config, ConfigError> {
    let (text, origin) = read(config)?;
    let mut raw: RawConfig = toml::from_str(&text).map_err(|source| ConfigError::Parse {
        path: origin,
        source,
    })?;
    if raw.bench.protocols.is_none() {
        raw.bench.protocols = Some(default_bench_protocols(cfg!(feature = "http2")));
    }
    Config::try_from(raw)
}

fn read(config: Option<&Path>) -> Result<(String, PathBuf), ConfigError> {
    let Some(path) = config else {
        let default = Path::new("netscope.toml");
        return if default.exists() {
            read_file(default)
        } else {
            Ok((String::new(), default.to_path_buf()))
        };
    };
    read_file(path)
}

fn read_file(path: &Path) -> Result<(String, PathBuf), ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok((text, path.to_path_buf()))
}
