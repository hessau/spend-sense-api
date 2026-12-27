use axum::{
    Json,
    http::{HeaderValue, header},
    response::Html,
    routing::get,
};
use spendsense_app::Readiness;
use spendsense_http::{
    config::{Config, Environment},
    oidc::Oidc,
    router_with_card_services,
};
use spendsense_postgres::Postgres;
use std::{error::Error, io, sync::Arc};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let config = Config::from_env().map_err(io::Error::other)?;
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new("spendsense_http=info,spendsense_postgres=info,tower_http=info")
        }))
        .try_init()?;

    let database = Arc::new(
        Postgres::connect(
            &config.database_url,
            config.database_max_connections,
            config.database_connect_timeout,
        )
        .await
        .map_err(|_| io::Error::other("database connection failed"))?,
    );
    database
        .migrate()
        .await
        .map_err(|_| io::Error::other("database migration failed"))?;
    let oidc = Arc::new(
        Oidc::discover(&config.oidc_issuer, &config.oidc_audience)
            .await
            .map_err(|_| io::Error::other("OIDC discovery failed"))?,
    );
    let profiles = Arc::new(spendsense_app::identity::UserProfiles::new(
        database.clone(),
    ));
    let reference_data = Arc::new(spendsense_app::reference_data::ReferenceData::new(
        database.clone(),
    ));
    let categories = Arc::new(spendsense_app::category::Categories::new(database.clone()));
    let accounts = Arc::new(spendsense_app::account::Accounts::new(database.clone()));
    let transactions = Arc::new(spendsense_app::transaction::Transactions::new(
        database.clone(),
    ));
    let readiness = Arc::new(Readiness::new(database.clone()));
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    tracing::info!(environment = ?config.environment, address = %listener.local_addr()?, "service started");
    let mut app = router_with_card_services(
        readiness,
        profiles,
        oidc,
        categories,
        reference_data,
        accounts,
        transactions,
        Some(database.clone()),
        Some(database.clone()),
        Some(database.clone()),
        Some(database.clone()),
    );
    if config.environment == Environment::Local {
        let auth_config = serde_json::json!({
            "domain": config.oidc_issuer.trim_start_matches("https://").trim_end_matches('/'),
            "clientId": config.auth0_client_id,
            "audience": config.oidc_audience,
        });
        let auth0_origin = config.oidc_issuer.trim_end_matches('/').to_owned();
        let content_security_policy = HeaderValue::from_str(&format!(
            "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self' {auth0_origin}; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        ))?;
        app = app.route(
            "/dev/auth-config.json",
            get(move || {
                let auth_config = auth_config.clone();
                async move { ([("cache-control", "no-store")], Json(auth_config)) }
            }),
        );
        app = app.route(
            "/dev/profile-test",
            get(move || {
                let content_security_policy = content_security_policy.clone();
                async move {
                    (
                        [
                            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                            (
                                header::REFERRER_POLICY,
                                HeaderValue::from_static("no-referrer"),
                            ),
                            (header::CONTENT_SECURITY_POLICY, content_security_policy),
                        ],
                        Html(include_str!("../../../dev/profile-test.html")),
                    )
                }
            }),
        );
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
