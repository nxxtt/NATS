//! Subcomando `config`.

use std::path::Path;

use netscope_core::config::{ConfigError, validate_protocol_features};

use crate::cli::{CliError, ConfigAction, features, load};

pub(crate) fn run(config: Option<&Path>, action: ConfigAction) -> Result<(), CliError> {
    let config = load(config)?;
    let errors = validate_protocol_features(&config, features());
    if !errors.is_empty() {
        return Err(CliError::Config(ConfigError::Invalid { errors }));
    }
    for warning in config.warnings() {
        eprintln!("aviso: {}", warning.message);
    }
    match action {
        ConfigAction::Validate => {
            println!("configuração válida");
            Ok(())
        }
        ConfigAction::Show => {
            let text = toml::to_string_pretty(&config).map_err(anyhow::Error::from)?;
            print!("{text}");
            Ok(())
        }
    }
}
