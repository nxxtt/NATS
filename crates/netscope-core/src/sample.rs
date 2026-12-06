//! Amostras temporais de throughput e latência.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::phase::{Direction, Phase};
use crate::units::{BitsPerSecond, MeasurementMethod, StreamId};

/// Amostra de throughput de uma fase, direção e stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThroughputSample {
    /// Instante da amostra, em milissegundos desde o início do teste.
    #[serde(with = "crate::serde_helpers::duration_ms")]
    pub at: Duration,
    /// Fase durante a qual a amostra foi coletada.
    pub phase: Phase,
    /// Direção medida.
    pub direction: Direction,
    /// Stream que originou a amostra, quando aplicável.
    pub stream: Option<StreamId>,
    /// Throughput de payload observado.
    pub bits_per_second: BitsPerSecond,
}

/// Amostra de latência de uma sonda.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencySample {
    /// Instante da amostra, em milissegundos desde o início do teste.
    #[serde(with = "crate::serde_helpers::duration_ms")]
    pub at: Duration,
    /// Fase durante a qual a amostra foi coletada.
    pub phase: Phase,
    /// Método usado para medir a latência.
    pub method: MeasurementMethod,
    /// Stream associado, quando aplicável.
    pub stream: Option<StreamId>,
    /// RTT medido. Timeouts não geram amostra, portanto nunca é zero por timeout.
    #[serde(with = "crate::serde_helpers::duration_ms")]
    pub rtt: Duration,
}

/// Série completa de amostras coletadas durante um teste.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SampleSeries {
    /// Amostras de throughput.
    #[serde(default)]
    pub throughput: Vec<ThroughputSample>,
    /// Amostras de latência.
    #[serde(default)]
    pub latency: Vec<LatencySample>,
}

/// Amostra interna enviada pelo canal de agregação.
#[derive(Debug, Clone, PartialEq)]
pub enum Sample {
    /// Amostra de throughput.
    Throughput(ThroughputSample),
    /// Amostra de latência.
    Latency(LatencySample),
}
