//! Núcleo de domínio do `netscope`.
//!
//! Este crate não faz I/O de rede: contém tipos, unidades, configuração
//! validada, relatório e regras de agregação.
#![deny(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod config;
pub mod error;
pub mod phase;
pub mod report;
pub mod sample;
pub mod units;

mod serialize;
