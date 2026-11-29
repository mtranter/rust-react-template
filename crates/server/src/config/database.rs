use super::AppConfig;
use app_bus::{Bus, NoBus, RedisBus};
use std::sync::Arc;

impl AppConfig {
    /// A `RedisBus` when `APP_REDIS_URL` is set. Unset, nothing is broadcast,
    /// which a server or worker refuses when `required`: a module that
    /// broadcasts would otherwise work nowhere and say so nowhere.
    pub fn bus(&self, required: bool) -> Result<Arc<dyn Bus>, Box<figment::Error>> {
        match self.redis_url.clone().filter(|url| !url.is_empty()) {
            Some(url) => Ok(Arc::new(RedisBus::new(
                url,
                self.redis_ca.clone().filter(|ca| !ca.is_empty()),
            ))),
            None if required => Err(Box::new(figment::Error::from(
                "refusing to start without APP_REDIS_URL: a module broadcasts between \
                 instances over the Redis or Valkey they share"
                    .to_string(),
            ))),
            None => Ok(Arc::new(NoBus)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_whose_modules_broadcast_refuses_to_start_without_the_bus() {
        let error = AppConfig::default().bus(true).err().expect("refused");
        assert!(error.to_string().contains("APP_REDIS_URL"));
    }

    #[test]
    fn an_empty_bus_url_counts_as_none() {
        let config = AppConfig {
            redis_url: Some(String::new()),
            ..AppConfig::default()
        };
        assert!(config.bus(true).is_err());
    }

    #[test]
    fn a_server_whose_modules_dont_broadcast_needs_no_bus() {
        assert!(AppConfig::default().bus(false).is_ok());
    }

    #[test]
    fn a_configured_bus_is_used_whether_or_not_it_is_required() {
        let config = AppConfig {
            redis_url: Some("redis://localhost:6379".to_string()),
            ..AppConfig::default()
        };
        assert!(config.bus(true).is_ok());
        assert!(config.bus(false).is_ok());
    }
}
