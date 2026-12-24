mod csp;
mod form_fields;
mod health;
mod proxies;
mod public;
mod routes;
mod startup;
mod telemetry;

use runique::prelude::*;

use base::{
    bot::{self, relay::CALLED_BY_SERVICES},
    common::database::redis_db,
    discord,
    settings::SETTINGS,
};
use runique::app::builder::RuniqueAppBuilder as builder;
use runique::axum::middleware::map_response;
use runique::tower_http::CompressionLevel;
use startup::{bot as typescript_bot, dashboard, seed};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    password_init(PasswordConfig::auto_with(Manual::Argon2));

    let mut config: RuniqueConfig = RuniqueConfig::from_env();
    // The dashboard's page is one of Runique's templates.
    if let Some(dist) = frontend::dashboard_dist() {
        config
            .static_files
            .templates_dir
            .push(dist.to_string_lossy().into_owned());
    }
    frontend::warn_if_not_built();
    // `PORT`: the dashboard's API and the hosts this server answers to.
    let port = config.server.port;

    let db_config = DatabaseConfig::from_env()?.build();
    let db = db_config.connect().await?;

    if std::env::args().nth(1).as_deref() == Some("seed") {
        return seed::run(&db).await;
    }

    // Kotbo's own limit: the members whose name Discord is asked for one page,
    // the others showing their identifier. Ten when this line is absent.
    discord::people::identities::ask_about_at_most(10);

    // The base of the absolute links Runique writes, such as `og_image`.
    let mut app = builder::new(config);
    match redis_db::connect_redis()? {
        Some(redis) => app = app.with_custom_db(redis),
        None => {
            eprintln!("REDIS_URL et REDIS_HOST absents : connexion au dashboard impossible")
        }
    }

    // The forms Runique renders, with Kotbo's look.
    for (field, content) in form_fields::FIELDS {
        app = app.with_component(field, content);
    }

    let app = app
        .routes(routes::routes())
        // As the bot, for who asks for neither.
        .with_lang("en")
        .with_public_url(&SETTINGS.dashboard_url)
        .with_database(db)
        .with_log(what_to_log)
        .statics()
        .middleware(|m| {
            m.csrf_exempt(CALLED_BY_SERVICES.to_vec())
                .with_lang(vec!["fr", "en"])
                .with_csp(csp::config)
                .with_trusted_proxies(proxies::config)
                .add_custom(|router| {
                    router
                        .layer(map_response(frontend::allow_outside_images))
                        .layer(map_response(bot::presence::tell_pages))
                })
                // Small JSON answers gain a few bytes and cost a third of the
                // throughput: only what fills a packet is compressed.
                .with_compression(|c| c.min_size(1024).level(CompressionLevel::Fastest))
                // Runique's own limits. Each visit without a cookie opens a
                // session for five minutes: 10 MB filled within seconds and
                // every new visitor was then refused.
                .with_session_memory_limit(128 * 1024 * 1024, 256 * 1024 * 1024)
                .with_session_cleanup_interval(5)
                .with_allowed_hosts(|h| {
                    h.host(format!("localhost:{port}"))
                        .host(format!("127.0.0.1:{port}"))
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

    let started = [dashboard::start(port).await, typescript_bot::start().await];
    let stopped = app.run().await;
    telemetry::flush().await;
    for upstream in started.iter().flatten() {
        upstream.shutdown().await;
    }
    stopped?;

    Ok(())
}

/// What fails while the port is under way: the errors a request ends on, the
/// queries that break or last more than a second. A template that breaks is
/// always said. On the console as before, and in
/// `logs/rework-rust.log`, one file a day. Everything at `WARN`: Runique lets
/// nothing lower through in production.
fn what_to_log(log: RuniqueLog) -> RuniqueLog {
    log.output(LogOutput::stdout())
        .output(LogOutput::file("logs/rework-rust.log"))
        .errors(|e| e.http(LogLevel::WARN).render(LogLevel::WARN))
        .db(|d| {
            d.connect(LogLevel::WARN)
                .query(LogLevel::WARN)
                .slow(LogLevel::WARN)
        })
}
