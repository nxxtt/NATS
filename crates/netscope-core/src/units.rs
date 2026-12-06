//! Unidades e identificadores fortemente tipados do domínio.

use std::fmt;
use std::num::NonZeroU8;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use uuid::Uuid;

/// Erro ao construir ou converter uma unidade do domínio.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum UnitError {
    /// O valor não é um número finito.
    #[error("valor não finito para {field}")]
    NonFinite {
        /// Nome do campo.
        field: &'static str,
    },
    /// O valor está fora do intervalo permitido.
    #[error("valor fora do intervalo para {field}: {value} (esperado entre {min} e {max})")]
    OutOfRange {
        /// Nome do campo.
        field: &'static str,
        /// Valor recebido.
        value: f64,
        /// Limite inferior.
        min: f64,
        /// Limite superior.
        max: f64,
    },
    /// O valor está abaixo do mínimo permitido.
    #[error("valor abaixo do mínimo para {field}: {value} (esperado >= {min})")]
    BelowMinimum {
        /// Nome do campo.
        field: &'static str,
        /// Valor recebido.
        value: f64,
        /// Limite inferior.
        min: f64,
    },
    /// O texto não está em um formato reconhecido.
    #[error("formato inválido para {field}: {value}")]
    InvalidFormat {
        /// Nome do campo.
        field: &'static str,
        /// Texto recebido.
        value: String,
    },
    /// O texto representa zero, que não é aceito.
    #[error("valor zero não permitido para {field}")]
    ZeroNotAllowed {
        /// Nome do campo.
        field: &'static str,
    },
    /// A conversão numérica excedeu o limite do tipo.
    #[error("overflow ao converter {field}: {value}")]
    Overflow {
        /// Nome do campo.
        field: &'static str,
        /// Texto recebido.
        value: String,
    },
}

/// Percentual no intervalo `0..=100`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Percent(f64);

impl Percent {
    /// Cria um percentual validado.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor não é finito ou está fora de `0..=100`.
    pub fn new(value: f64) -> Result<Self, UnitError> {
        ensure_finite("percent", value)?;
        if !(0.0..=100.0).contains(&value) {
            return Err(UnitError::OutOfRange {
                field: "percent",
                value,
                min: 0.0,
                max: 100.0,
            });
        }
        Ok(Self(value))
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Serialize for Percent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(PercentVisitor)
    }
}

struct PercentVisitor;

impl Visitor<'_> for PercentVisitor {
    type Value = Percent;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("percentual numérico ou texto como \"1%\"")
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Percent::new(value).map_err(E::custom)
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let value = u32::try_from(value).map_err(|_| E::custom("percentual fora do intervalo"))?;
        Percent::new(f64::from(value)).map_err(E::custom)
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let value = i32::try_from(value).map_err(|_| E::custom("percentual fora do intervalo"))?;
        Percent::new(f64::from(value)).map_err(E::custom)
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let raw = value.trim().trim_end_matches('%');
        let parsed = raw.parse::<f64>().map_err(E::custom)?;
        Percent::new(parsed).map_err(E::custom)
    }
}

/// Razão no intervalo `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Ratio(f64);

impl Ratio {
    /// Cria uma razão validada.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor não é finito ou está fora de `0..=1`.
    pub fn new(value: f64) -> Result<Self, UnitError> {
        ensure_finite("ratio", value)?;
        if !(0.0..=1.0).contains(&value) {
            return Err(UnitError::OutOfRange {
                field: "ratio",
                value,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(Self(value))
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Serialize for Ratio {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Ratio {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Coeficiente de variação, sempre não negativo.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Cv(f64);

impl Cv {
    /// Cria um coeficiente de variação validado.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor não é finito ou é negativo.
    pub fn new(value: f64) -> Result<Self, UnitError> {
        ensure_finite("cv", value)?;
        if value < 0.0 {
            return Err(UnitError::BelowMinimum {
                field: "cv",
                value,
                min: 0.0,
            });
        }
        Ok(Self(value))
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Serialize for Cv {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Cv {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Razão de overhead de transporte, sempre maior ou igual a `1`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct OverheadRatio(f64);

impl OverheadRatio {
    /// Cria uma razão de overhead validada.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor não é finito ou é menor que `1`.
    pub fn new(value: f64) -> Result<Self, UnitError> {
        ensure_finite("overhead_ratio", value)?;
        if value < 1.0 {
            return Err(UnitError::BelowMinimum {
                field: "overhead_ratio",
                value,
                min: 1.0,
            });
        }
        Ok(Self(value))
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Serialize for OverheadRatio {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for OverheadRatio {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Eficiência, sempre não negativa.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Efficiency(f64);

impl Efficiency {
    /// Cria uma eficiência validada.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor não é finito ou é negativo.
    pub fn new(value: f64) -> Result<Self, UnitError> {
        ensure_finite("efficiency", value)?;
        if value < 0.0 {
            return Err(UnitError::BelowMinimum {
                field: "efficiency",
                value,
                min: 0.0,
            });
        }
        Ok(Self(value))
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Serialize for Efficiency {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Efficiency {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Quantidade de bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ByteCount(u64);

impl ByteCount {
    /// Cria a partir de uma quantidade de bytes.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Retorna a quantidade de bytes.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl FromStr for ByteCount {
    type Err = UnitError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        parse_scaled(
            input,
            "bytes",
            &[
                ("b", 1),
                ("kb", 1_000),
                ("mb", 1_000_000),
                ("gb", 1_000_000_000),
                ("tb", 1_000_000_000_000),
                ("kib", 1_024),
                ("mib", 1_048_576),
                ("gib", 1_073_741_824),
                ("tib", 1_099_511_627_776),
            ],
        )
        .map(Self)
    }
}

impl Serialize for ByteCount {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u64(self.0)
    }
}

impl<'de> Deserialize<'de> for ByteCount {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(ByteCountVisitor)
    }
}

struct ByteCountVisitor;

impl Visitor<'_> for ByteCountVisitor {
    type Value = ByteCount;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("bytes como inteiro ou texto com unidade")
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ByteCount(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u64::try_from(value).map(ByteCount).map_err(E::custom)
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        value.parse().map_err(E::custom)
    }
}

/// Taxa em bits por segundo, em base decimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BitsPerSecond(u64);

impl BitsPerSecond {
    /// Cria a partir de bits por segundo.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Retorna os bits por segundo.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl FromStr for BitsPerSecond {
    type Err = UnitError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        parse_scaled(
            input,
            "bits_per_second",
            &[
                ("bps", 1),
                ("kbps", 1_000),
                ("mbps", 1_000_000),
                ("gbps", 1_000_000_000),
                ("tbps", 1_000_000_000_000),
            ],
        )
        .map(Self)
    }
}

impl Serialize for BitsPerSecond {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u64(self.0)
    }
}

impl<'de> Deserialize<'de> for BitsPerSecond {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(BitsPerSecondVisitor)
    }
}

struct BitsPerSecondVisitor;

impl Visitor<'_> for BitsPerSecondVisitor {
    type Value = BitsPerSecond;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("taxa como inteiro ou texto com unidade")
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(BitsPerSecond(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u64::try_from(value).map(BitsPerSecond).map_err(E::custom)
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        value.parse().map_err(E::custom)
    }
}

/// Identificador único de um teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TestId(Uuid);

impl TestId {
    /// Gera um identificador novo, ordenável por tempo.
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// Retorna o UUID subjacente.
    #[must_use]
    pub const fn get(self) -> Uuid {
        self.0
    }
}

impl Default for TestId {
    fn default() -> Self {
        Self::new()
    }
}

/// Identificador de um fluxo de medição, sempre maior que zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamId(NonZeroU8);

impl StreamId {
    /// Cria um identificador de fluxo validado.
    ///
    /// # Errors
    ///
    /// Retorna erro quando o valor é zero.
    pub fn new(value: u8) -> Result<Self, UnitError> {
        NonZeroU8::new(value)
            .map(Self)
            .ok_or(UnitError::ZeroNotAllowed { field: "stream" })
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }
}

impl Serialize for StreamId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(self.0.get())
    }
}

impl<'de> Deserialize<'de> for StreamId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Número de sequência monotônico.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Sequence(u64);

impl Sequence {
    /// Cria um número de sequência.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Duração em milissegundos.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Millis(u64);

impl Millis {
    /// Cria uma duração em milissegundos.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Duração com sinal em milissegundos.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SignedMillis(i64);

impl SignedMillis {
    /// Cria uma duração com sinal em milissegundos.
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Retorna o valor numérico.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Protocolo de transporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportProtocol {
    /// TCP.
    Tcp,
    /// UDP.
    Udp,
    /// QUIC.
    Quic,
    /// ICMP.
    Icmp,
}

/// Protocolo de aplicação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationProtocol {
    /// HTTP/1.1.
    Http1,
    /// HTTP/2.
    Http2,
    /// HTTP/3.
    Http3,
    /// DNS.
    Dns,
    /// TLS.
    Tls,
    /// Nenhum protocolo de aplicação.
    None,
}

/// Método de medição de latência.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementMethod {
    /// Consulta DNS.
    DnsLookup,
    /// Echo ICMP.
    IcmpEcho,
    /// Conexão TCP.
    TcpConnect,
    /// Handshake TLS.
    TlsHandshake,
    /// Handshake QUIC.
    QuicHandshake,
    /// Echo UDP.
    UdpEcho,
    /// TTFB de HTTP.
    HttpTtfb,
}

/// Protocolo de aplicação selecionado para um teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolSelection {
    /// Seleção automática.
    Auto,
    /// HTTP/1.1.
    Http1,
    /// HTTP/2.
    Http2,
    /// HTTP/3.
    Http3,
}

/// Protocolos efetivamente negociados em uma medição.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolInfo {
    /// Protocolo de transporte.
    pub transport: TransportProtocol,
    /// Protocolo de aplicação.
    pub application: ApplicationProtocol,
    /// Controle de congestionamento, quando conhecido.
    pub congestion_control: Option<String>,
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), UnitError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(UnitError::NonFinite { field })
    }
}

fn parse_scaled(input: &str, field: &'static str, units: &[(&str, u64)]) -> Result<u64, UnitError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(invalid_format(field, trimmed));
    }
    if let Ok(value) = trimmed.parse::<u64>() {
        return Ok(value);
    }

    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .ok_or_else(|| invalid_format(field, trimmed))?;
    if split == 0 {
        return Err(invalid_format(field, trimmed));
    }

    let number = trimmed[..split]
        .parse::<u64>()
        .map_err(|_| UnitError::Overflow {
            field,
            value: trimmed.to_owned(),
        })?;
    let unit = trimmed[split..].trim().to_ascii_lowercase();
    let multiplier = units
        .iter()
        .find(|(name, _)| *name == unit)
        .map(|(_, multiplier)| *multiplier)
        .ok_or_else(|| invalid_format(field, trimmed))?;

    number
        .checked_mul(multiplier)
        .ok_or_else(|| UnitError::Overflow {
            field,
            value: trimmed.to_owned(),
        })
}

fn invalid_format(field: &'static str, value: &str) -> UnitError {
    UnitError::InvalidFormat {
        field,
        value: value.to_owned(),
    }
}
