//! The connections to Discord, from the start of the bot to its stop.
use std::error::Error;

use runique::{
    prelude::*,
    tokio::{select, signal, sync::watch, task::JoinSet, time::timeout},
};
use twilight_gateway::{
    CloseFrame, ConfigBuilder, Event, EventTypeFlags, Shard, StreamExt, bucket,
    queue::InMemoryQueue,
};
use twilight_model::gateway::connection_info::BotConnectionInfo;

use super::{
    asked,
    events::{self, Hearing},
    interactions, kept_sessions,
    modules::MODULES,
    received, tasks,
    under_way::{self, STOP_TIME},
};
use base_bot::presence;
use base_discord::requests::api::as_bot;
use base_settings::SETTINGS;
use discord_shared::{
    checks::flags,
    sending::latency,
    server::{counts, servers, uptime},
    voices::{voice, voice_connection},
};

/// What is read of all that Discord sends, with what the modules listen to; the rest is
/// passed over unread.
const HEARD: EventTypeFlags = EventTypeFlags::INTERACTION_CREATE
    .union(EventTypeFlags::READY)
    .union(EventTypeFlags::RESUMED)
    .union(EventTypeFlags::GATEWAY_HEARTBEAT_ACK)
    // For the bot itself to speak in voice.
    .union(EventTypeFlags::VOICE_STATE_UPDATE)
    .union(EventTypeFlags::VOICE_SERVER_UPDATE);

/// What says who is in voice.
const WHO_IS_WHERE: EventTypeFlags = EventTypeFlags::VOICE_STATE_UPDATE
    .union(EventTypeFlags::GUILD_CREATE)
    .union(EventTypeFlags::GUILD_DELETE);

/// Answers until the process is asked to stop.
pub async fn run(engine: AEngine) -> Result<(), Box<dyn Error>> {
    uptime::begin();
    // Refused when one is there already, which does as well.
    _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let info: BotConnectionInfo = as_bot("/gateway/bot").await?;
    let limit = info.session_start_limit;
    let reset_after = Duration::from_millis(limit.reset_after);
    let queue = InMemoryQueue::new(
        limit.max_concurrency,
        limit.remaining,
        reset_after,
        limit.total,
    );
    flags::keep_read(engine.db.clone()).await;
    presence::refresh().await;
    servers::keep_read(engine.db.clone()).await;
    counts::keep_writing(&engine.db);

    let (stop, stopped) = watch::channel(false);
    let mut connections = JoinSet::new();
    let config = ConfigBuilder::new(SETTINGS.discord_token.clone(), events::intents())
        .queue(queue)
        .build();
    for id in bucket(0, 1, info.shards) {
        let config = ConfigBuilder::from(config.clone());
        let config = kept_sessions::resumed(&engine, id, events::intents(), config).await;
        let shard = Shard::with_config(id, config.build());
        connections.spawn(listen(shard, engine.clone(), stopped.clone()));
    }
    let on_time = tokio::spawn(tasks::run_on_time(engine.clone(), stopped.clone()));
    let on_request = tokio::spawn(asked::keep_doing(engine.clone(), stopped));

    let is_cut = select! {
        () = asked_to_stop() => false,
        () = all_ended(&mut connections) => true,
    };
    // While Discord can still be told.
    voice_connection::end_all().await;
    _ = stop.send(true);
    all_ended(&mut connections).await;
    if let Err(error) = on_time.await {
        tracing::error!(%error, "tâches planifiées interrompues");
    }
    if let Err(error) = on_request.await {
        tracing::error!(%error, "demandes du dashboard interrompues");
    }
    counts::flush(&engine.db).await;
    for module in MODULES {
        if let Some(write) = module.before_stop {
            write(&engine).await;
        }
    }
    if is_cut {
        return Err("Discord a fermé toutes les connexions du bot".into());
    }
    Ok(())
}

async fn all_ended(connections: &mut JoinSet<()>) {
    while let Some(ended) = connections.join_next().await {
        if let Err(error) = ended {
            tracing::error!(%error, "connexion à Discord interrompue");
        }
    }
}

/// Ctrl+C, or what `systemctl stop` sends.
async fn asked_to_stop() {
    let interrupted = async {
        if signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminated = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut terminated) => {
                terminated.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminated = std::future::pending::<()>();
    select! {
        () = interrupted => {}
        () = terminated => {}
    }
}

async fn listen(
    mut shard: Shard<InMemoryQueue>,
    engine: AEngine,
    mut stopped: watch::Receiver<bool>,
) {
    let id = shard.id();
    voice_connection::reached_by(id, shard.sender());
    let heard = HEARD | events::wanted();
    let mut answers = JoinSet::new();
    let mut hearing = Hearing::new(engine.clone());
    loop {
        let event = select! {
            event = received::next_event(&mut shard, heard) => event,
            _ = stopped.changed() => break,
        };
        match event {
            Some(Ok(Event::InteractionCreate(created))) => {
                hearing.hear(Event::InteractionCreate(created.clone()));
                answers.spawn(interactions::answer(engine.clone(), created.0));
            }
            Some(Ok(Event::GatewayHeartbeatAck)) => {
                if let Some(last) = shard.latency().recent().first() {
                    latency::heard(id.number(), *last);
                }
            }
            Some(Ok(Event::Ready(_))) => {
                voice::forget(kept_sessions::is_of(id));
                println!("Bot Discord : connexion {id} ouverte");
            }
            Some(Ok(Event::Resumed)) => {
                voice::caught_up(kept_sessions::is_of(id));
                println!("Bot Discord : connexion {id} reprise");
            }
            Some(Ok(event)) => hearing.hear(event),
            Some(Err(error)) => {
                let why = received::why(&error);
                tracing::warn!(shard = id.number(), why, "message de Discord illisible");
            }
            None => {
                tracing::error!(
                    shard = id.number(),
                    "connexion refusée par Discord : jeton erroné, ou événements privilégiés \
                     non autorisés sur le portail des développeurs"
                );
                return;
            }
        }
        under_way::forget_ended(&mut answers);
    }

    tokio::join!(
        under_way::finish(&mut answers, "réponses"),
        hearing.finish(),
    );
    close(shard, &engine).await;
}

/// Closes the connection without ending its session, for the next start to take it up.
async fn close(mut shard: Shard<InMemoryQueue>, engine: &AEngine) {
    shard.close(CloseFrame::RESUME);
    let closed = async {
        while let Some(event) = shard.next_event(WHO_IS_WHERE).await {
            match event {
                Ok(Event::GatewayClose(_)) | Err(_) => break,
                // The next start takes the session up after it: it would never be told.
                Ok(event) => _ = voice::note(&event),
            }
        }
    };
    if timeout(STOP_TIME, closed).await.is_err() {
        tracing::warn!("Discord n'a pas confirmé la fermeture");
    }
    if let (Some(session), Some(address)) = (shard.session(), shard.resume_url()) {
        kept_sessions::leave(engine, shard.id(), events::intents(), session, address).await;
    }
}
