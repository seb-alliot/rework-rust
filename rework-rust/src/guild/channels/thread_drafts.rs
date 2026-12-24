//! What a member is making in the tab of the threads and hasn't saved: rules, a
//! panel, or one more button for a panel that is saved. It is kept in Redis with its
//! rows until all of it is saved at once, or for an hour after its last change:
//! nothing of it is in the tables.
//!
//! A member has a few places for each kind, and each place is a key: reading them all
//! lists what they are making. The keys name the server and the member, who only ever
//! reaches their own. They are out of `guild:<id>:`: a write of the dashboard doesn't
//! empty them.
use redis::{AsyncCommands, RedisError, RedisResult, aio::ConnectionManager};
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

use crate::{
    common::{
        crypto::{hex, random_bytes},
        redis_db::shared_redis,
        response::Failure,
    },
    guild::access::InGuild,
};

/// Counted again from each change.
const KEPT_SECONDS: u64 = 60 * 60;
/// How many of each kind a member has at most, in a server.
pub const MOST: usize = 3;
/// How the id of a draft starts. Those of the tables hold no dash.
const DRAFT: &str = "draft-";

const RULES_SETTINGS: [&str; 12] = [
    "name",
    "enabled",
    "channelId",
    "trigger",
    "conditions",
    "namingMode",
    "archiveMinutes",
    "renamePermission",
    "allowBots",
    "rejectAction",
    "rejectDelaySeconds",
    "rejectMessage",
];
const PANEL_SETTINGS: [&str; 8] = [
    "name",
    "enabled",
    "channelId",
    "title",
    "description",
    "color",
    "imageUrl",
    "logChannelId",
];

#[derive(Clone, Copy)]
pub enum Making {
    Rules,
    Panel,
    /// A new button of a saved panel, the one its draft names.
    Button,
}

impl Making {
    fn keys(self, member: &InGuild) -> [String; MOST] {
        let made = match self {
            Self::Rules => "rules",
            Self::Panel => "panel",
            Self::Button => "button",
        };
        let (guild_id, user_id) = (&member.guild_id, &member.session.user_id);
        std::array::from_fn(|place| {
            format!(
                "kotbo:thread-draft:{guild_id}:{user_id}:{made}:{}",
                place + 1
            )
        })
    }

    fn settings(self) -> &'static [&'static str] {
        match self {
            Self::Rules => &RULES_SETTINGS,
            Self::Panel => &PANEL_SETTINGS,
            Self::Button => &[],
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Draft {
    /// Stands for the id it doesn't have yet.
    pub id: String,
    /// The saved panel a new button is for.
    pub panel_id: Option<String>,
    /// The buttons that were started after a new one and are saved already, the next one
    /// first: it goes before them.
    pub before: Vec<String>,
    /// In microseconds: they are listed in that order.
    pub started_at: i64,
    /// Its fields, as the page sends them: they are checked once it is saved.
    pub settings: Map<String, Value>,
    /// Those of a new button hold it alone.
    pub rows: Vec<Value>,
}

impl Draft {
    /// Where a new button goes among those saved, whose ids are `ids`: the page shows
    /// them in the order they were started.
    pub fn place_among(&self, ids: &[String]) -> usize {
        let next = self.before.iter();
        let mut next = next.filter_map(|next| ids.iter().position(|id| id == next));
        next.next().unwrap_or(ids.len())
    }
}

/// Whether `id` is the one of a draft.
pub fn is_draft(id: &str) -> bool {
    id.starts_with(DRAFT)
}

/// The id of new rules, or of a new panel.
pub fn new_draft_id() -> String {
    format!("{DRAFT}{}", new_id())
}

/// Tells a draft, or a row of one, from the others.
pub fn new_id() -> String {
    match random_bytes::<8>() {
        Some(bytes) => hex(&bytes),
        None => format!("{:016x}", Utc::now().timestamp_micros()),
    }
}

/// Those in progress, the last one started at the end.
pub async fn all(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
) -> Result<Vec<Draft>, Failure> {
    let places = read(&mut connection(engine)?, &making.keys(member)).await?;
    let mut drafts: Vec<Draft> = places.into_iter().flatten().collect();
    drafts.sort_by_key(|draft| draft.started_at);
    Ok(drafts)
}

/// The new buttons of the saved panel `panel_id`.
pub async fn new_buttons_of(
    engine: &AEngine,
    member: &InGuild,
    panel_id: &str,
) -> Result<Vec<Draft>, Failure> {
    let mut drafts = all(engine, member, Making::Button).await?;
    drafts.retain(|draft| draft.panel_id.as_deref() == Some(panel_id));
    Ok(drafts)
}

/// The new button `saved` is now in its panel, as `id`: those started before it that
/// aren't stay before it.
pub async fn stay_before(
    engine: &AEngine,
    member: &InGuild,
    saved: &Draft,
    id: &str,
) -> Result<(), Failure> {
    let panel_id = saved.panel_id.as_deref().unwrap_or_default();
    for other in new_buttons_of(engine, member, panel_id).await? {
        if other.started_at >= saved.started_at {
            continue;
        }
        // Gone meanwhile, it has no place to keep.
        let Some(mut held) = find(engine, member, Making::Button, &other.id).await? else {
            continue;
        };
        let mut before = vec![id.to_string()];
        before.extend(saved.before.iter().cloned());
        held.draft.before = before;
        held.save().await?;
    }
    Ok(())
}

/// The draft `id`; refused when it expired, or was removed.
pub async fn opened(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<Draft, Failure> {
    let drafts = all(engine, member, making).await?;
    let found = drafts.into_iter().find(|draft| draft.id == id);
    found.ok_or_else(gone)
}

/// Two changes go one after the other: each writes a whole draft, a page sends its
/// fields while a row is being saved, and two new ones can't take the same place.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Begins `draft`; refused when each place is taken.
pub async fn start(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    draft: Draft,
) -> Result<Draft, Failure> {
    let mut redis = connection(engine)?;
    let turn = TURN.lock().await;
    let keys = making.keys(member);
    let places = read(&mut redis, &keys).await?;
    let mut places = keys.into_iter().zip(places);
    let Some((key, _)) = places.find(|(_, kept)| kept.is_none()) else {
        let why = t("dashboard.cm_drafts_full");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let held = HeldDraft {
        redis,
        key,
        names: making.settings(),
        draft: Draft {
            started_at: Utc::now().timestamp_micros(),
            ..draft
        },
        _turn: turn,
    };
    held.save().await
}

/// A draft nothing else changes until it is saved. Dropped, it stays as it was.
pub struct HeldDraft {
    redis: ConnectionManager,
    key: String,
    /// The names of the fields it takes.
    names: &'static [&'static str],
    pub draft: Draft,
    _turn: tokio::sync::MutexGuard<'static, ()>,
}

/// Holds the draft `id`, refused as `opened` does.
pub async fn hold(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<HeldDraft, Failure> {
    find(engine, member, making, id).await?.ok_or_else(gone)
}

/// Holds the new button `id` of the saved panel `panel_id`.
pub async fn hold_new_button(
    engine: &AEngine,
    member: &InGuild,
    panel_id: &str,
    id: &str,
) -> Result<HeldDraft, Failure> {
    let held = hold(engine, member, Making::Button, id).await?;
    if held.draft.panel_id.as_deref() == Some(panel_id) {
        Ok(held)
    } else {
        Err(gone())
    }
}

/// Drops the draft `id`. One that is already gone is no failure.
pub async fn forget(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<(), Failure> {
    match find(engine, member, making, id).await? {
        Some(held) => held.forget().await,
        None => Ok(()),
    }
}

impl HeldDraft {
    /// Takes the fields of `sent` it knows.
    pub fn take(&mut self, mut sent: Map<String, Value>) {
        for name in self.names {
            if let Some(value) = sent.remove(*name) {
                self.draft.settings.insert((*name).to_string(), value);
            }
        }
    }

    /// Keeps it for an hour more.
    pub async fn save(mut self) -> Result<Draft, Failure> {
        let text = serde_json::to_string(&self.draft)?;
        let kept: RedisResult<()> = self
            .redis
            .set_ex(self.key.as_str(), text, KEPT_SECONDS)
            .await;
        kept.map_err(unavailable)?;
        Ok(self.draft)
    }

    /// Leaves its place to another one.
    pub async fn forget(mut self) -> Result<(), Failure> {
        let _: usize = self
            .redis
            .del(self.key.as_str())
            .await
            .map_err(unavailable)?;
        Ok(())
    }
}

async fn find(
    engine: &AEngine,
    member: &InGuild,
    making: Making,
    id: &str,
) -> Result<Option<HeldDraft>, Failure> {
    let mut redis = connection(engine)?;
    let turn = TURN.lock().await;
    let keys = making.keys(member);
    let places = read(&mut redis, &keys).await?;
    let mut kept = keys
        .into_iter()
        .zip(places)
        .filter_map(|(key, draft)| Some((key, draft?)));
    let found = kept.find(|(_, draft)| draft.id == id);
    Ok(found.map(|(key, draft)| HeldDraft {
        redis,
        key,
        names: making.settings(),
        draft,
        _turn: turn,
    }))
}

/// What each place holds. One that can't be read is free.
async fn read(
    redis: &mut ConnectionManager,
    keys: &[String; MOST],
) -> Result<Vec<Option<Draft>>, Failure> {
    let kept: Vec<Option<String>> = redis.mget(keys).await.map_err(unavailable)?;
    let read = |(key, kept): (&String, Option<String>)| {
        serde_json::from_str(&kept?)
            .inspect_err(|error| tracing::warn!(%error, key, "brouillon illisible"))
            .ok()
    };
    Ok(keys.iter().zip(kept).map(read).collect())
}

pub(super) fn connection(engine: &AEngine) -> Result<ConnectionManager, Failure> {
    shared_redis(engine).ok_or_else(|| {
        tracing::error!("brouillons indisponibles : REDIS_URL et REDIS_HOST sont absents");
        failed()
    })
}

pub(super) fn unavailable(error: RedisError) -> Failure {
    tracing::error!(%error, "brouillons indisponibles");
    failed()
}

fn failed() -> Failure {
    Failure::refused(StatusCode::SERVICE_UNAVAILABLE, &t("api.internal"))
}

fn gone() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.thread_draft_gone"))
}
