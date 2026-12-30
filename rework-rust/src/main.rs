mod csp;
mod proxies;
mod routes;

use runique::prelude::*;

use base_bot::{
    self as bot,
    relay::{CALLED_BY_SERVICES, COUNTED_CLICKS},
};
use base_discord_people::identities;
use base_redis::connection;
use base_settings::{SETTINGS, repository};
use runique::app::builder::RuniqueAppBuilder as builder;
use runique::axum::middleware::{from_fn, map_response};
use runique::tower_http::CompressionLevel;
use startup::{bot as typescript_bot, seed};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    repository::find()?;
    password_init(PasswordConfig::auto_with(Manual::Argon2));

    let config: RuniqueConfig = RuniqueConfig::from_env();
    // `PORT`: the dashboard's API and the hosts this server answers to.
    let port = config.server.listen.port;

    let db_config = DatabaseConfig::from_env()?.build();
    let db = db_config.connect().await?;

    let mut arguments = std::env::args().skip(1);
    let order = arguments.next().unwrap_or_default();
    if order == "seed" {
        return seed::run(&db).await;
    }
    // The bot writes its own journal: two processes turning over one file would lose lines.
    let journal = if order.is_empty() {
        "logs/rework-rust.log"
    } else {
        "logs/discord-bot.log"
    };

    // Kotbo's own limit: the members whose name Discord is asked for one page,
    // the others showing their identifier. Ten when this line is absent.
    identities::ask_about_at_most(10);

    // The base of the absolute links Runique writes, such as `og_image`.
    let mut app = builder::new(config);
    match connection::connect_redis()? {
        Some(redis) => app = app.with_custom_db(redis),
        None => {
            eprintln!("REDIS_URL et REDIS_HOST absents : connexion au dashboard impossible")
        }
    }

    // `<kotbo.…>` in the templates: the components Kotbo's projects share.
    app = app.with_tera(shared_ui::register);
    // The modules the pages import, listed once.
    app = app.with_tera(import_maps::register);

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
        .with_log(|log| what_to_log(log, journal))
        .statics()
        .middleware(|m| {
            m.csrf_exempt([&CALLED_BY_SERVICES[..], &[COUNTED_CLICKS]].concat())
                .with_lang(vec!["fr", "en"])
                .with_csp(csp::config)
                .with_trusted_proxies(proxies::config)
                .add_custom(|router| {
                    router
                        .layer(from_fn(bot::blocked_instance::refuse_while_blocked))
                        .layer(map_response(frontend::allow_outside_images))
                        .layer(map_response(bot::presence::tell_pages))
                        // The outermost: a server's own domain opens little else.
                        .layer(from_fn(guild_custom_domains::check_host))
                })
                // Small JSON answers gain a few bytes and cost a third of the
                // throughput: only what fills a packet is compressed.
                .with_compression(|c| c.min_size(1024).level(CompressionLevel::Fastest))
                // Runique's own limits. Each visit without a cookie opens a
                // session for five minutes: 10 MB filled within seconds and
                // every new visitor was then refused.
                .with_session_memory_limit(128 * 1024 * 1024, 256 * 1024 * 1024)
                .with_session_cleanup_interval(5)
                .with_session_duration(base_auth::session::LIFETIME)
                // Members come back from Discord and Stripe signed in.
                .with_session_from_links(true)
                // Checked by `check_host`, which knows the servers' own domains too.
                // The list still tells where a page may redirect.
                .with_allowed_hosts(|h| {
                    h.enabled(false)
                        .host(format!("localhost:{port}"))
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

    // The bot on Discord: the same base, Redis and languages, without the pages.
    match order.as_str() {
        "" => {}
        "bot" => return discord_bot::run(app.engine.clone()).await,
        "bot-takes" | "bot-leaves" => {
            let names: Vec<String> = arguments.collect();
            return discord_bot::share(&app.engine, &names, order == "bot-takes").await;
        }
        _ => return Err(format!("{order} : ordre inconnu").into()),
    }

    guild_custom_domains::keep_read(app.engine.db.clone()).await;
    let bot = typescript_bot::start().await;
    let stopped = app.run().await;
    telemetry::flush().await;
    if let Some(bot) = &bot {
        bot.shutdown().await;
    }
    stopped?;

    Ok(())
}

/// What fails while the port is under way: the errors a request ends on, the
/// queries that break or last more than a second. A template that breaks is
/// always said. On the console as before, and in
/// `journal`, one file a day. Everything at `WARN`: Runique lets
/// nothing lower through in production.
fn what_to_log(log: RuniqueLog, journal: &str) -> RuniqueLog {
    log.output(LogOutput::stdout())
        .output(LogOutput::file(journal))
        .errors(|e| e.http(LogLevel::WARN).render(LogLevel::WARN))
        .db(|d| {
            d.connect(LogLevel::WARN)
                .query(LogLevel::WARN)
                .slow(LogLevel::WARN)
        })
}
