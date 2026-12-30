//! What the dashboard asks of the modules, which only this process can do.
use runique::{
    prelude::*,
    tokio::{sync::watch, task::JoinSet, time::sleep},
};

use super::{modules, under_way};
use base_bot::presence;
use base_redis::{
    asked_of_bot::{self, AskedOfBot},
    connection::connect_redis,
};
use discord_shared::{module::Request, owner, servers};

const AFTER_A_CUT: Duration = Duration::from_secs(2);

/// Does what is asked, until the bot stops.
pub async fn keep_doing(engine: AEngine, stopped: watch::Receiver<bool>) {
    let mut redis = match connect_redis() {
        Ok(Some(redis)) => redis,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, "demandes du dashboard impossibles à lire");
            return;
        }
    };
    let mut under_way = JoinSet::new();
    // Looked at between two readings: cut halfway, one would lose what it just took.
    while !*stopped.borrow() {
        match asked_of_bot::next(&mut redis).await {
            Ok(Some(asked)) => {
                under_way.spawn(answer(engine.clone(), asked));
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, "demandes du dashboard illisibles");
                sleep(AFTER_A_CUT).await;
            }
        }
        under_way::forget_ended(&mut under_way);
    }
    under_way::finish(&mut under_way, "demandes du dashboard").await;
}

async fn answer(engine: AEngine, asked: AskedOfBot) {
    if asked.is_too_late() {
        return;
    }
    let (id, name) = (asked.id.clone(), asked.name.clone());
    let done = run(&engine, asked).await;
    if let Err(why) = &done {
        tracing::error!(name, why, "demande du dashboard en échec");
    }
    asked_of_bot::give_answer(&engine, &id, done).await;
}

async fn run(engine: &AEngine, asked: AskedOfBot) -> Result<serde_json::Value, String> {
    let declared = modules::one_of(|module| module.requests, |each| each.name == asked.name);
    let Some((module, declared)) = declared.filter(|(module, _)| module.key == Some(&asked.module))
    else {
        return Err("demande inconnue du bot".to_string());
    };
    let is_ours = owner::is_ours(engine, None, module.key).await;
    if !is_ours || presence::is_blocked() || !servers::is_served_here(&asked.guild_id) {
        return Err("ce serveur ou ce module n'est pas à ce bot".to_string());
    }
    let request = Request {
        engine: engine.clone(),
        guild_id: asked.guild_id,
        body: asked.body,
    };
    let done = (declared.run)(&request).await;
    done.map_err(|failure| failure.to_string())
}
