//! Layering (later wins): defaults → optional `config.toml` → `APP_*` env vars →
//! `DATABASE_URL` (its conventional name, not `APP_DATABASE_URL`).

use figment::{
    Figment,
    providers::{Env, Format, Serialized, Toml},
};
use serde::{Deserialize, Serialize};

mod assistant;
mod auth;
mod database;

pub use assistant::agent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Dev,
    Test,
    Prod,
}

/// Taken raw, not through `Env`, which parses each value: an all-digit subject
/// or client id (as Google issues) would be a number, and `true` a bool.
const RAW: [&str; 6] = [
    "agent_model",
    "bootstrap_admins",
    "first_party_clients",
    "oidc_client_id",
    "oidc_scopes",
    "oidc_extra_params",
];

/// [`AppConfig::validate`] refuses to start in prod while this is in effect.
const DEV_JWT_SECRET: &str = "dev-only-insecure-secret-change-me";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub env: Environment,
    pub database_url: String,
    pub db_max_connections: u32,
    pub cors_origin: String,
    /// Ignored when `jwt_issuer` is set.
    pub jwt_secret: String,
    /// OIDC issuer; when set, tokens are verified via its JWKS instead of the secret.
    pub jwt_issuer: Option<String>,
    /// Unset disables audience checking.
    pub jwt_audience: Option<String>,
    /// Where clients reach the server, which the URLs it advertises to MCP
    /// clients start with. Unset, each request's `Host` and `X-Forwarded-*`
    /// headers say.
    pub public_url: Option<String>,
    /// The scope a token must grant for `/mcp` (a Cognito resource server's
    /// custom scope, `https://api.example.com/mcp`), unless its `aud` is the
    /// MCP resource's URL. Unset, any valid token is taken.
    pub mcp_scope: Option<String>,
    /// How long the `worker` bin waits between polls once nothing is due.
    pub worker_poll_ms: u64,
    /// How often, in seconds, each `worker` compacts the outbox (ADR 0033),
    /// each on its own schedule.
    pub outbox_compact_every: u64,
    /// The Redis or Valkey that server instances and workers broadcast to
    /// each other over (ADR 0039): `rediss://user:password@host:6379` for
    /// TLS, as ElastiCache Serverless for Valkey requires. Required once any
    /// module broadcasts.
    pub redis_url: Option<String>,
    /// The CA certificate (PEM) a `rediss://` Redis's certificate is checked
    /// against, in place of the public roots, for one signed by a private
    /// CA. Unset (or empty), the public roots, which ElastiCache's are under.
    pub redis_ca: Option<String>,
    /// Subjects (the token's `sub`), comma-separated, that always hold `admin`
    /// whatever `access` assigns: how a fresh app gets its first admin.
    pub bootstrap_admins: String,
    /// The embedded SPA's public client id at the `jwt_issuer`.
    pub oidc_client_id: Option<String>,
    /// The app's own client ids, comma- or space-separated: a token another client obtained
    /// names that client as the agent acting (ADR 0025). Unset (or empty), `oidc_client_id`.
    pub first_party_clients: Option<String>,
    /// Scopes the SPA requests beyond `openid profile email`, space-separated
    /// as in OAuth's `scope` (`offline_access api://app/.default`).
    pub oidc_scopes: String,
    /// Parameters the SPA adds to its authorization request, space-separated
    /// `key=value` pairs (`audience=https://api.example.com`).
    pub oidc_extra_params: String,
    /// The assistant's model id (Spec 0012): Anthropic's with `ANTHROPIC_API_KEY` or
    /// `ANTHROPIC_AUTH_TOKEN` set, else a Bedrock model or inference-profile id.
    /// Unset (or empty), the assistant is off.
    pub agent_model: Option<String>,
    /// The tool calls one of the assistant's turns may make.
    pub agent_max_tool_calls: u32,
    /// The tokens the model may answer with, per turn.
    pub agent_max_output_tokens: u32,
    /// How many of a conversation's latest messages the model is sent.
    pub agent_history_messages: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
            env: Environment::Dev,
            database_url: "postgres://app:app@localhost:5432/app".to_string(),
            db_max_connections: 10,
            cors_origin: "http://localhost:5173".to_string(),
            jwt_secret: DEV_JWT_SECRET.to_string(),
            jwt_issuer: None,
            jwt_audience: None,
            public_url: None,
            mcp_scope: None,
            worker_poll_ms: 1000,
            outbox_compact_every: app_db::Worker::COMPACT_EVERY.num_seconds() as u64,
            redis_url: None,
            redis_ca: None,
            bootstrap_admins: String::new(),
            oidc_client_id: None,
            first_party_clients: None,
            oidc_scopes: String::new(),
            oidc_extra_params: String::new(),
            agent_model: None,
            agent_max_tool_calls: ::assistant::Settings::default().max_tool_calls,
            agent_max_output_tokens: ::assistant::Settings::default().max_output_tokens,
            agent_history_messages: ::assistant::Settings::default().history_messages,
        }
    }
}

impl AppConfig {
    /// The error is boxed: `figment::Error` is large, and this is a cold path.
    pub fn load() -> Result<Self, Box<figment::Error>> {
        let config = Self::read()?;
        config.validate()?;
        Ok(config)
    }

    fn read() -> Result<Self, Box<figment::Error>> {
        let raw = RAW.into_iter().filter_map(|key| {
            std::env::var(format!("APP_{}", key.to_ascii_uppercase()))
                .ok()
                .map(|value| (key, value))
        });
        Self::figment(raw).extract().map_err(Box::new)
    }

    fn figment<'a>(raw: impl IntoIterator<Item = (&'a str, String)>) -> Figment {
        let figment = Figment::from(Serialized::defaults(AppConfig::default()))
            .merge(Toml::file("config.toml"))
            .merge(Env::prefixed("APP_").ignore(&RAW))
            .merge(
                Env::raw()
                    .only(&["DATABASE_URL"])
                    .map(|key| key.as_str().to_ascii_lowercase().into()),
            );
        raw.into_iter().fold(figment, |figment, (key, value)| {
            figment.merge(Serialized::default(key, value))
        })
    }

    pub fn validate(&self) -> Result<(), Box<figment::Error>> {
        self.validate_serving(cfg!(feature = "embed-frontend"))
    }

    fn validate_serving(&self, spa_embedded: bool) -> Result<(), Box<figment::Error>> {
        self.validate_issuer(spa_embedded)?;
        self.validate_agent()?;
        self.validate_extra_params()
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn is_prod(&self) -> bool {
        self.env == Environment::Prod
    }
}

fn refuse(message: &str) -> Result<(), Box<figment::Error>> {
    Err(Box::new(figment::Error::from(message.to_string())))
}
