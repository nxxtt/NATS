//! Auxiliares de serialização compartilhados pelos tipos de domínio.

use std::time::Duration;

/// Converte milissegundos em `Duration`, rejeitando valores não finitos ou negativos.
pub(crate) fn duration_from_millis(millis: f64) -> Result<Duration, &'static str> {
    if !millis.is_finite() || millis < 0.0 {
        return Err("duração inválida");
    }

    Duration::try_from_secs_f64(millis / 1000.0).map_err(|_| "duração inválida")
}

/// Serializa `Duration` como número JSON em milissegundos.
pub(crate) mod duration_ms {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::Duration;

    pub(crate) fn serialize<S>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(duration.as_secs_f64() * 1000.0)
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Duration, D::Error>
    where
        D: Deserializer<'de>,
    {
        let millis = f64::deserialize(deserializer)?;
        super::duration_from_millis(millis).map_err(serde::de::Error::custom)
    }
}
