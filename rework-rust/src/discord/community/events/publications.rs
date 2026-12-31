//! The drafts that publish by themselves: at a date, or once the server has enough
//! members.
use std::sync::LazyLock;

use runique::prelude::{tokio::sync::Mutex, *};

use base_database::{data_server::data_server_of, db::now};
use base_discord::server_content::server;
use base_writing::sent_values::date_in;
use discord_shared::{
    checks::failures::Failed,
    module::Heard,
    sending::deliver_once::{Delivery, Outcome},
    server::servers,
};
use entities_community_life::event::{ActiveModel, Column, Entity, EventStatus, Model};
use guild_events::{on_discord::held_on, publication};

const PENDING: &str = "PENDING";
const TRIGGERED: &str = "TRIGGERED";
const FAILED: &str = "FAILED";

/// The publications that failed once the server had enough members, by server: the event,
/// and when it was first tried. In memory: after a restart, the next arrival tries again.
static TO_TRY_AGAIN: LazyLock<Mutex<HashMap<String, HashMap<Pk, NaiveDateTime>>>> =
    LazyLock::new(Mutex::default);

/// Every minute: the events whose date came, and those to try again.
pub async fn publish_due(engine: &AEngine) -> Result<(), Failed> {
    let now = now();
    for event in waiting_for(&engine.db, "SCHEDULED", None).await? {
        let due_at = event.trigger_value.as_deref().and_then(date_in);
        let Some(due_at) = due_at.filter(|due_at| *due_at <= now) else {
            continue;
        };
        let guild_id = match held_on(&event).await {
            Ok(guild_id) => guild_id,
            Err(error) => {
                tracing::warn!(%error, event_id = %event.id, "serveur d'un événement inconnu");
                continue;
            }
        };
        if servers::is_still_served(&guild_id).await {
            publish(engine, &guild_id, &event, due_at, now).await;
        }
    }
    let servers: Vec<String> = TO_TRY_AGAIN.lock().await.keys().cloned().collect();
    for guild_id in &servers {
        if servers::is_still_served(guild_id).await {
            publish_for_members(engine, guild_id, now).await?;
        } else {
            TO_TRY_AGAIN.lock().await.remove(guild_id);
        }
    }
    Ok(())
}

pub async fn member_arrived(heard: &Heard) -> Result<(), Failed> {
    match &heard.guild_id {
        Some(guild_id) => publish_for_members(&heard.engine, guild_id, now()).await,
        None => Ok(()),
    }
}

/// The drafts that wait for `trigger`, those of the data of a server when it is said.
async fn waiting_for(db: &ADb, trigger: &str, data_id: Option<&str>) -> Result<Vec<Model>, DbErr> {
    let mut waiting = search!(Entity =>
        Status eq EventStatus::Draft, TriggerType eq trigger, TriggerStatus eq PENDING);
    if let Some(data_id) = data_id {
        waiting = waiting.filter(Column::GuildId.eq(data_id));
    }
    waiting.all(db).await
}

/// Publishes the events that waited for the server to have that many members.
async fn publish_for_members(
    engine: &AEngine,
    guild_id: &str,
    now: NaiveDateTime,
) -> Result<(), Failed> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let waiting = waiting_for(db, "MEMBER_COUNT", Some(&data_id)).await?;
    let mut failed = HashMap::new();
    if !waiting.is_empty() {
        // The number known may be older than this arrival.
        let server = server::read_again(guild_id).await?;
        let members = server
            .as_ref()
            .as_ref()
            .and_then(|server| server.member_count)
            .unwrap_or(0);
        let before = TO_TRY_AGAIN.lock().await.get(guild_id).cloned();
        for event in waiting {
            let target = event.trigger_value.as_deref().and_then(whole_number);
            if target.is_none_or(|target| members < target) || held_on(&event).await? != guild_id {
                continue;
            }
            let first_try = before.as_ref().and_then(|before| before.get(&event.id));
            let due_at = first_try.copied().unwrap_or(now);
            match publish(engine, guild_id, &event, due_at, now).await {
                // Another pass may still fail.
                Outcome::TriedAgain | Outcome::Left => {
                    failed.insert(event.id, due_at);
                }
                Outcome::Sent | Outcome::GivenUp => {}
            }
        }
    }
    let mut to_try_again = TO_TRY_AGAIN.lock().await;
    if failed.is_empty() {
        to_try_again.remove(guild_id);
    } else {
        to_try_again.insert(guild_id.to_string(), failed);
    }
    Ok(())
}

/// The number a text begins with.
fn whole_number(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let digits = text.find(|sign: char| !sign.is_ascii_digit());
    text[..digits.unwrap_or(text.len())].parse().ok()
}

async fn publish(
    engine: &AEngine,
    guild_id: &str,
    event: &Model,
    due_at: NaiveDateTime,
    now: NaiveDateTime,
) -> Outcome {
    let db = &engine.db;
    let id = event.id.as_str();
    let delivery = Delivery {
        label: &format!("publication de l'événement {id}"),
        due_at,
        now,
    };
    let claim = mark(db, id, PENDING, TRIGGERED);
    let send = async { Ok(publication::publish_due(engine, guild_id, event).await?) };
    let release = async { mark(db, id, TRIGGERED, PENDING).await.map(|_| ()) };
    let outcome = delivery.make(claim, send, release).await;
    match outcome {
        Outcome::Sent => tracing::info!(event_id = id, "événement publié à son heure"),
        Outcome::GivenUp => {
            if let Err(error) = mark(db, id, TRIGGERED, FAILED).await {
                tracing::error!(%error, event_id = id, "échec de publication non noté");
            }
        }
        Outcome::Left | Outcome::TriedAgain => {}
    }
    outcome
}

/// `false` when the draft was no longer `from`.
async fn mark(db: &ADb, event_id: &str, from: &str, to: &str) -> Result<bool, DbErr> {
    let marked = Entity::update_many()
        .set(ActiveModel {
            trigger_status: Set(to.to_string()),
            ..Default::default()
        })
        .filter(Column::Id.eq(event_id))
        .filter(Column::Status.eq(EventStatus::Draft))
        .filter(Column::TriggerStatus.eq(from))
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}
