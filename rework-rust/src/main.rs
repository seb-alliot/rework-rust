use runique::prelude::*;
mod auth;
mod bot;
mod branding;
mod common;
mod discord;
mod entities;
mod forms;
mod frontend;
mod guild;
mod health;
mod notifications;
mod settings;
mod startup;
mod telemetry;
mod url;
mod user;

use bot::relay::CALLED_BY_SERVICES;
use common::redis_db;
use runique::app::builder::RuniqueAppBuilder as builder;
use settings::SETTINGS;
use startup::{bot as typescript_bot, dashboard, seed};

/// This server in development, as `with_allowed_hosts` names it.
const API_URL: &str = "http://localhost:3000";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    password_init(PasswordConfig::auto_with(Manual::Argon2));

    let config: RuniqueConfig = RuniqueConfig::from_env();

    let db_config = DatabaseConfig::from_env()?.build();
    let db = db_config.connect().await?;

    if std::env::args().nth(1).as_deref() == Some("seed") {
        return seed::run(&db).await;
    }

    let mut app = builder::new(config);
    match redis_db::connect_redis()? {
        Some(redis) => app = app.with_custom_db(redis),
        None => {
            eprintln!("REDIS_URL et REDIS_HOST absents : connexion au dashboard impossible")
        }
    }

    let mut app = app
        .routes(url::routes())
        .with_database(db)
        .statics()
        .middleware(|m| {
            m.csrf_exempt(CALLED_BY_SERVICES.to_vec())
                .with_session_memory_limit(5 * 1024 * 1024, 10 * 1024 * 1024)
                .with_session_cleanup_interval(5)
                .with_allowed_hosts(|h| {
                    h.host(API_URL)
                        .host("127.0.0.1:3000")
                        // Where signing in redirects: Runique refuses the others.
                        .host("discord.com")
                        .host(SETTINGS.dashboard_host())
                })
                .with_cors(|c| {
                    SETTINGS
                        .extra_origins
                        .iter()
                        .fold(c.origin(&SETTINGS.dashboard_origin), |c, origin| {
                            c.origin(origin)
                        })
                        .allow_credentials(true)
                })
        })
        .build()
        .await
        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
    // Added once built: outside the middlewares, as Runique's static files.
    app.router = frontend::serve(std::mem::take(&mut app.router));

    let started = [
        dashboard::start(API_URL).await,
        typescript_bot::start().await,
    ];
    let stopped = app.run().await;
    telemetry::flush().await;
    for upstream in started.iter().flatten() {
        upstream.shutdown().await;
    }
    stopped?;

    Ok(())
}
