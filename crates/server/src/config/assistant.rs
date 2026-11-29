use super::{AppConfig, refuse};

impl AppConfig {
    pub(super) fn validate_agent(&self) -> Result<(), Box<figment::Error>> {
        if self.agent_max_output_tokens == 0 || self.agent_history_messages == 0 {
            return refuse(
                "refusing to start with APP_AGENT_MAX_OUTPUT_TOKENS or APP_AGENT_HISTORY_MESSAGES \
                 0: the assistant could answer nothing, or send the model no message",
            );
        }
        Ok(())
    }

    /// The assistant's settings, `APP_AGENT_*`.
    pub fn agent(&self) -> assistant::Settings {
        assistant::Settings {
            model: self
                .agent_model
                .as_deref()
                .map(str::trim)
                .filter(|model| !model.is_empty())
                .map(str::to_owned),
            max_tool_calls: self.agent_max_tool_calls,
            max_output_tokens: self.agent_max_output_tokens,
            history_messages: self.agent_history_messages,
        }
    }
}

/// The assistant's settings as `AppConfig::load` reads them, for its module to build its model
/// from. Every binary that serves the assistant loads its config first, refusing to start on
/// one that doesn't read, so the defaults stand in only for `dump-spec`, which builds no model.
pub fn agent() -> assistant::Settings {
    AppConfig::read()
        .map(|config| config.agent())
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::result_large_err)]
mod tests {
    use super::*;

    #[test]
    fn the_assistant_is_off_with_the_specs_limits_by_default() {
        figment::Jail::expect_with(|_| {
            let config: AppConfig = AppConfig::figment([]).extract()?;
            assert_eq!(
                config.agent(),
                assistant::Settings {
                    model: None,
                    max_tool_calls: 10,
                    max_output_tokens: 4096,
                    history_messages: 50,
                }
            );
            Ok(())
        });
    }

    #[test]
    fn each_agent_setting_is_overridden_by_its_variable() {
        figment::Jail::expect_with(|jail| {
            jail.set_env("APP_AGENT_MAX_TOOL_CALLS", "3");
            jail.set_env("APP_AGENT_MAX_OUTPUT_TOKENS", "1024");
            jail.set_env("APP_AGENT_HISTORY_MESSAGES", "20");
            let model = "eu.anthropic.claude-sonnet-4-5-20250929-v1:0";
            let config: AppConfig =
                AppConfig::figment([("agent_model", model.to_string())]).extract()?;
            assert_eq!(
                config.agent(),
                assistant::Settings {
                    model: Some(model.to_string()),
                    max_tool_calls: 3,
                    max_output_tokens: 1024,
                    history_messages: 20,
                }
            );
            Ok(())
        });
    }

    #[test]
    fn an_agent_limit_that_isnt_a_number_doesnt_load() {
        figment::Jail::expect_with(|jail| {
            jail.set_env("APP_AGENT_MAX_TOOL_CALLS", "ten");
            assert!(AppConfig::figment([]).extract::<AppConfig>().is_err());
            Ok(())
        });
    }

    #[test]
    fn an_empty_agent_model_leaves_the_assistant_off() {
        let config = AppConfig {
            agent_model: Some("  ".to_string()),
            ..AppConfig::default()
        };
        assert_eq!(config.agent().model, None);
    }

    #[test]
    fn no_output_tokens_or_history_refuses_to_start() {
        for config in [
            AppConfig {
                agent_max_output_tokens: 0,
                ..AppConfig::default()
            },
            AppConfig {
                agent_history_messages: 0,
                ..AppConfig::default()
            },
        ] {
            let error = config.validate().expect_err("refused");
            assert!(error.to_string().contains("APP_AGENT_"), "{error}");
        }
    }
}
