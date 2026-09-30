use std::{env, net::SocketAddr, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Local,
    Test,
    Staging,
    Production,
}

impl Environment {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "local" => Ok(Self::Local),
            "test" => Ok(Self::Test),
            "staging" => Ok(Self::Staging),
            "production" => Ok(Self::Production),
            _ => Err("APP_ENV must be local, test, staging, or production".into()),
        }
    }
}

pub struct Config {
    pub environment: Environment,
    pub bind: SocketAddr,
    pub database_url: String,
    pub oidc_issuer: String,
    pub oidc_audience: String,
    pub auth0_client_id: Option<String>,
    pub database_max_connections: u32,
    pub database_connect_timeout: Duration,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let environment =
            Environment::parse(&env::var("APP_ENV").unwrap_or_else(|_| "local".into()))?;
        let bind = env::var("HTTP_BIND")
            .unwrap_or_else(|_| "127.0.0.1:3000".into())
            .parse()
            .map_err(|_| "HTTP_BIND must be a socket address, such as 127.0.0.1:3000")?;
        let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
        if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
            return Err("DATABASE_URL must be a PostgreSQL connection URL".into());
        }
        let database_max_connections = env::var("DATABASE_MAX_CONNECTIONS")
            .unwrap_or_else(|_| "10".into())
            .parse::<u32>()
            .map_err(|_| "DATABASE_MAX_CONNECTIONS must be a positive integer")?;
        if database_max_connections == 0 {
            return Err("DATABASE_MAX_CONNECTIONS must be a positive integer".into());
        }
        let seconds = env::var("DATABASE_CONNECT_TIMEOUT_SECS")
            .unwrap_or_else(|_| "5".into())
            .parse::<u64>()
            .map_err(|_| "DATABASE_CONNECT_TIMEOUT_SECS must be a positive integer")?;
        if seconds == 0 {
            return Err("DATABASE_CONNECT_TIMEOUT_SECS must be a positive integer".into());
        }
        let oidc_issuer = env::var("OIDC_ISSUER").map_err(|_| "OIDC_ISSUER is required")?;
        if !oidc_issuer.starts_with("https://") || !oidc_issuer.ends_with('/') {
            return Err("OIDC_ISSUER must be an HTTPS issuer URL ending in /".into());
        }
        let oidc_audience = env::var("OIDC_AUDIENCE").map_err(|_| "OIDC_AUDIENCE is required")?;
        if oidc_audience.trim().is_empty() {
            return Err("OIDC_AUDIENCE must not be empty".into());
        }
        let auth0_client_id = env::var("AUTH0_CLIENT_ID")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        Ok(Self {
            oidc_issuer,
            oidc_audience,
            auth0_client_id,
            environment,
            bind,
            database_url,
            database_max_connections,
            database_connect_timeout: Duration::from_secs(seconds),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;

    #[test]
    fn rejects_unknown_environment() {
        assert!(Environment::parse("prod").is_err());
        assert_eq!(
            Environment::parse("production").unwrap(),
            Environment::Production
        );
    }
}
