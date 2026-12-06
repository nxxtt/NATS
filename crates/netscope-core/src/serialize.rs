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

/// Serializa `Option<Duration>` como milissegundos ou `null`.
pub(crate) mod option_duration_ms {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::Duration;

    // A assinatura `&Option<Duration>` é imposta pelo `#[serde(with = ...)]`.
    #[allow(clippy::ref_option)]
    pub(crate) fn serialize<S>(
        duration: &Option<Duration>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match duration {
            Some(duration) => serializer.serialize_some(&(duration.as_secs_f64() * 1000.0)),
            None => serializer.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Option<Duration>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let millis = Option::<f64>::deserialize(deserializer)?;
        millis
            .map(super::duration_from_millis)
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}

/// Serializa `Vec<Duration>` como lista de milissegundos.
pub(crate) mod duration_vec_ms {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::Duration;

    pub(crate) fn serialize<S>(durations: &[Duration], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_seq(
            durations
                .iter()
                .map(|duration| duration.as_secs_f64() * 1000.0),
        )
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Vec<Duration>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let millis = Vec::<f64>::deserialize(deserializer)?;
        millis
            .into_iter()
            .map(super::duration_from_millis)
            .collect::<Result<Vec<_>, _>>()
            .map_err(serde::de::Error::custom)
    }
}
