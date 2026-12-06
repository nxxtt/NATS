//! Parser único de alvos `host[:porta]`.

use std::fmt;
use std::net::Ipv6Addr;

/// Host e porta opcional de um alvo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPort {
    /// Host sem colchetes (IPv6 literal é devolvido sem `[]`).
    pub host: String,
    /// Porta explícita, se houver.
    pub port: Option<u16>,
}

/// Erro de sintaxe de `host[:porta]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPortError {
    reason: &'static str,
}

impl fmt::Display for HostPortError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.reason)
    }
}

impl std::error::Error for HostPortError {}

fn invalid(reason: &'static str) -> HostPortError {
    HostPortError { reason }
}

/// Interpreta `host[:porta]` com IPv6 literal entre colchetes.
///
/// Rejeita esquema, caminho, credenciais e porta fora de 1–65535.
///
/// # Errors
///
/// Retorna [`HostPortError`] quando a sintaxe não é `host[:porta]` válida.
pub fn parse_host_port(raw: &str) -> Result<HostPort, HostPortError> {
    if raw.is_empty() {
        return Err(invalid("alvo vazio"));
    }
    if raw.chars().any(|ch| matches!(ch, '/' | '@' | '?' | '#')) {
        return Err(invalid(
            "alvo não pode conter esquema, caminho ou credenciais",
        ));
    }

    let (host, port) = if let Some(rest) = raw.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return Err(invalid("IPv6 literal sem `]`"));
        };
        let host = &rest[..end];
        let after = &rest[end + 1..];
        if host.parse::<Ipv6Addr>().is_err() {
            return Err(invalid("IPv6 literal inválido"));
        }
        let port = match after {
            "" => None,
            rest => {
                Some(parse_port(rest.strip_prefix(':').ok_or_else(|| {
                    invalid("esperado `:porta` após o IPv6 literal")
                })?)?)
            }
        };
        (host, port)
    } else {
        if raw.contains(['[', ']']) {
            return Err(invalid("colchetes só são válidos em IPv6 literal"));
        }
        match raw.rfind(':') {
            Some(index) => {
                let host = &raw[..index];
                if host.contains(':') {
                    return Err(invalid("IPv6 literal exige colchetes"));
                }
                (host, Some(parse_port(&raw[index + 1..])?))
            }
            None => (raw, None),
        }
    };

    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(invalid("host vazio ou com espaços"));
    }

    Ok(HostPort {
        host: host.to_owned(),
        port,
    })
}

fn parse_port(raw: &str) -> Result<u16, HostPortError> {
    let port: u16 = raw.parse().map_err(|_| invalid("porta inválida"))?;
    if port == 0 {
        return Err(invalid("porta deve estar entre 1 e 65535"));
    }
    Ok(port)
}
