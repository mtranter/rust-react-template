use super::{AppConfig, DEV_JWT_SECRET, refuse};
use crate::sign_in::{BASE_SCOPES, SignIn};
use std::collections::BTreeMap;

impl AppConfig {
    pub(super) fn validate_issuer(&self, spa_embedded: bool) -> Result<(), Box<figment::Error>> {
        // Without this, a copy-paste prod deploy would accept tokens anyone can forge.
        if self.is_prod() && self.jwt_issuer.is_none() && self.jwt_secret == DEV_JWT_SECRET {
            return refuse(
                "refusing to start in prod with the built-in dev JWT secret: \
                 set APP_JWT_SECRET, or configure APP_JWT_ISSUER for JWKS verification",
            );
        }
        // Without this, the SPA could sign no one in, and every guarded screen would be a 401.
        if self.is_prod() && spa_embedded && self.jwt_issuer.is_some() && self.client_id().is_none()
        {
            return refuse(
                "refusing to start in prod with APP_JWT_ISSUER set but APP_OIDC_CLIENT_ID unset: \
                 the embedded SPA signs in at the issuer as that client",
            );
        }
        Ok(())
    }

    pub(super) fn validate_extra_params(&self) -> Result<(), Box<figment::Error>> {
        self.extra_params().map(|_| ()).map_err(|message| {
            Box::new(figment::Error::from(format!(
                "refusing to start: APP_OIDC_EXTRA_PARAMS {message}"
            )))
        })
    }

    /// The SPA's sign-in settings, which `/auth/config` serves: `None` without
    /// an issuer, when there is nothing to sign in with.
    pub fn sign_in(&self) -> Option<SignIn> {
        let issuer = self.jwt_issuer.clone()?;
        let mut scopes: Vec<String> = BASE_SCOPES.map(str::to_owned).to_vec();
        for scope in self.oidc_scopes.split_whitespace() {
            if !scopes.iter().any(|s| s == scope) {
                scopes.push(scope.to_owned());
            }
        }
        Some(SignIn {
            issuer,
            client_id: self.client_id(),
            scopes,
            extra_params: self.extra_params().unwrap_or_default(),
        })
    }

    fn client_id(&self) -> Option<String> {
        self.oidc_client_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    }

    /// `APP_OIDC_EXTRA_PARAMS`' `key=value` pairs; the error says which isn't one.
    fn extra_params(&self) -> Result<BTreeMap<String, String>, String> {
        self.oidc_extra_params
            .split_whitespace()
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) if !key.is_empty() => Ok((key.to_owned(), value.to_owned())),
                _ => Err(format!("has `{pair}`, which isn't a `key=value` pair")),
            })
            .collect()
    }

    /// `APP_BOOTSTRAP_ADMINS`, each trimmed, without empty entries.
    pub fn bootstrap_admins(&self) -> Vec<String> {
        self.bootstrap_admins
            .split(',')
            .map(str::trim)
            .filter(|subject| !subject.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// `APP_FIRST_PARTY_CLIENTS`, else `APP_OIDC_CLIENT_ID`.
    pub fn first_party_clients(&self) -> Vec<String> {
        let listed: Vec<String> = self
            .first_party_clients
            .as_deref()
            .unwrap_or_default()
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|client| !client.is_empty())
            .map(str::to_owned)
            .collect();
        if listed.is_empty() {
            self.client_id().into_iter().collect()
        } else {
            listed
        }
    }
}

#[cfg(test)]
#[allow(clippy::result_large_err)]
mod tests {
    use super::*;
    use crate::config::Environment;

    fn prod() -> AppConfig {
        AppConfig {
            env: Environment::Prod,
            ..AppConfig::default()
        }
    }

    #[test]
    fn dev_default_is_accepted_outside_prod() {
        assert!(AppConfig::default().validate().is_ok());
    }

    #[test]
    fn prod_rejects_the_builtin_dev_secret() {
        assert!(prod().validate().is_err());
    }

    #[test]
    fn prod_accepts_a_replaced_secret() {
        let config = AppConfig {
            jwt_secret: "a-real-deployment-secret".to_string(),
            ..prod()
        };
        assert!(config.validate().is_ok());
    }

    #[test]
    fn prod_accepts_jwks_mode_since_the_secret_is_unused() {
        let config = AppConfig {
            jwt_issuer: Some("https://issuer.example.com".to_string()),
            ..prod()
        };
        assert!(config.validate_serving(false).is_ok());
    }

    fn with_issuer(config: AppConfig) -> AppConfig {
        AppConfig {
            jwt_issuer: Some(ISSUER.to_string()),
            ..config
        }
    }

    const ISSUER: &str = "https://issuer.example.com/";

    #[test]
    fn prod_with_the_spa_embedded_refuses_an_issuer_without_a_client_id() {
        for client_id in [None, Some("  ".to_string())] {
            let config = AppConfig {
                oidc_client_id: client_id,
                ..with_issuer(prod())
            };
            let error = config.validate_serving(true).expect_err("refused");
            assert!(error.to_string().contains("APP_JWT_ISSUER"), "{error}");
            assert!(error.to_string().contains("APP_OIDC_CLIENT_ID"), "{error}");
        }
    }

    #[test]
    fn an_issuer_without_a_client_id_starts_outside_prod_or_without_the_spa() {
        assert!(with_issuer(prod()).validate_serving(false).is_ok());
        for env in [Environment::Dev, Environment::Test] {
            let config = AppConfig {
                env,
                ..with_issuer(AppConfig::default())
            };
            assert!(config.validate_serving(true).is_ok());
        }
    }

    #[test]
    fn prod_with_the_spa_embedded_starts_with_an_issuer_and_a_client_id() {
        let config = AppConfig {
            oidc_client_id: Some("spa".to_string()),
            ..with_issuer(prod())
        };
        assert!(config.validate_serving(true).is_ok());
    }

    #[test]
    fn without_an_issuer_there_is_no_sign_in() {
        let config = AppConfig {
            oidc_client_id: Some("spa".to_string()),
            ..AppConfig::default()
        };
        assert_eq!(config.sign_in(), None);
    }

    #[test]
    fn sign_in_requests_the_base_scopes_then_the_extra_ones_once_each() {
        let config = AppConfig {
            oidc_client_id: Some("spa".to_string()),
            oidc_scopes: " offline_access  email api://app/.default ".to_string(),
            oidc_extra_params: "audience=https://api.example.com prompt=login".to_string(),
            ..with_issuer(AppConfig::default())
        };
        assert_eq!(
            config.sign_in(),
            Some(SignIn {
                issuer: ISSUER.to_string(),
                client_id: Some("spa".to_string()),
                scopes: [
                    "openid",
                    "profile",
                    "email",
                    "offline_access",
                    "api://app/.default"
                ]
                .map(str::to_owned)
                .to_vec(),
                extra_params: BTreeMap::from([
                    (
                        "audience".to_string(),
                        "https://api.example.com".to_string()
                    ),
                    ("prompt".to_string(), "login".to_string()),
                ]),
            })
        );
    }

    #[test]
    fn an_extra_param_that_isnt_a_key_value_pair_refuses_to_start() {
        for params in ["audience", "=value", "audience=x prompt"] {
            let config = AppConfig {
                oidc_extra_params: params.to_string(),
                ..AppConfig::default()
            };
            let error = config.validate().expect_err(params);
            assert!(
                error.to_string().contains("APP_OIDC_EXTRA_PARAMS"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_value_may_hold_an_equals_sign() {
        let config = AppConfig {
            oidc_extra_params: "claims={\"a\":1}=x".to_string(),
            ..AppConfig::default()
        };
        assert_eq!(
            config.extra_params(),
            Ok(BTreeMap::from([(
                "claims".to_string(),
                "{\"a\":1}=x".to_string()
            )]))
        );
    }

    #[test]
    fn the_sign_in_settings_are_read_as_strings_however_they_look() {
        figment::Jail::expect_with(|_| {
            let config: AppConfig = AppConfig::figment([
                ("oidc_client_id", "12345".to_string()),
                ("oidc_scopes", "true".to_string()),
                ("oidc_extra_params", "a=1".to_string()),
            ])
            .extract()?;
            assert_eq!(config.oidc_client_id.as_deref(), Some("12345"));
            assert_eq!(config.oidc_scopes, "true");
            assert_eq!(config.oidc_extra_params, "a=1");
            Ok(())
        });
    }

    #[test]
    fn the_first_party_clients_are_listed_by_comma_or_space_and_default_to_the_spas() {
        let config = AppConfig {
            oidc_client_id: Some("spa".to_string()),
            first_party_clients: Some(" spa, mobile  admin-cli,".to_string()),
            ..AppConfig::default()
        };
        assert_eq!(config.first_party_clients(), ["spa", "mobile", "admin-cli"]);
        let unset = AppConfig {
            first_party_clients: Some(" ".to_string()),
            ..config
        };
        assert_eq!(unset.first_party_clients(), ["spa"]);
        assert!(AppConfig::default().first_party_clients().is_empty());
    }

    #[test]
    fn bootstrap_admins_are_a_comma_separated_list() {
        let config = AppConfig {
            bootstrap_admins: " ada, ,auth0|bob ,".to_string(),
            ..AppConfig::default()
        };
        assert_eq!(config.bootstrap_admins(), ["ada", "auth0|bob"]);
        assert!(AppConfig::default().bootstrap_admins().is_empty());
    }

    #[test]
    fn a_bootstrap_admin_whose_subject_reads_as_a_number_or_bool_is_still_a_subject() {
        figment::Jail::expect_with(|_| {
            for raw in ["12345", "true", "109876543210987654321", "12345,ada"] {
                let config: AppConfig = AppConfig::figment([("bootstrap_admins", raw.to_string())])
                    .extract()
                    .unwrap_or_else(|err| panic!("{raw}: {err}"));
                assert_eq!(config.bootstrap_admins.as_str(), raw);
            }
            Ok(())
        });
    }
}
