//! The names the members show: when they arrive, and when they change it.
// Bot: aegis.module.ts, `checkNickname`, `onMemberUpdate`.
use std::sync::{Mutex, PoisonError};

use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::{
    api,
    queue::{self, Job, Purpose, Source},
    scope::is_member_left_alone,
    settings,
    text::{excerpt, fingerprint, prepare},
};
use crate::refused;
use base_discord::server_content::server::{self, Member};
use discord_shared::{failures::Failed, module::Heard};
use entities_protection::aegis_detection::Entity;

const LONGEST_EXCERPT: usize = 100;
const MOST_KEPT: usize = 50_000;

/// The name each member last showed, by server and member: Discord tells of any change of
/// a member, and doesn't say which.
static LAST_NAMES: LazyLock<Mutex<HashMap<(String, String), String>>> =
    LazyLock::new(Mutex::default);

/// Remembers the name; gives the one the member had.
fn replace_name(guild_id: &str, user_id: &str, name: &str) -> Option<String> {
    let mut names = LAST_NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (guild_id.to_string(), user_id.to_string());
    if names.len() >= MOST_KEPT && !names.contains_key(&key) {
        names.clear();
    }
    names.insert(key, fingerprint(name))
}

/// The member as described everywhere else.
fn described<T: Serialize>(member: &T) -> Option<Member> {
    let described = serde_json::to_value(member).ok()?;
    serde_json::from_value(described).ok()
}

pub async fn on_member(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = heard.guild_id.as_deref() else {
        return Ok(());
    };
    let (member, is_arrival) = match &heard.event {
        Event::MemberAdd(arrival) if !arrival.user.bot => (described(&arrival.member), true),
        Event::MemberUpdate(update) if !update.user.bot => (described(&**update), false),
        _ => return Ok(()),
    };
    let Some(member) = member else {
        return Ok(());
    };
    let engine = &heard.engine;
    let db = &engine.db;
    let settings = settings::when_on(db, guild_id).await?;
    let Some(settings) = settings.filter(|settings| settings.analyze_nicknames) else {
        return Ok(());
    };
    if !api::is_set() {
        return Ok(());
    }
    let name = member.shown_name();
    let kept = excerpt(name, LONGEST_EXCERPT);
    let before = replace_name(guild_id, member.id(), name);
    if !is_arrival {
        let is_same = match before {
            Some(before) => before == fingerprint(name),
            // Since a restart: the staff isn't told twice of the same name.
            None => was_noticed(db, guild_id, member.id(), &kept).await?,
        };
        if is_same {
            return Ok(());
        }
    }
    let Some(text) = prepare(name) else {
        return Ok(());
    };
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let is_exempt = is_member_left_alone(db, server, &member, &settings).await?;
    if is_exempt && !settings.analyze_exempt {
        return Ok(());
    }
    let job = Job {
        source: Source::Nickname,
        purpose: Purpose::Live,
        guild_id: guild_id.to_string(),
        channel_id: String::new(),
        counted_in: String::new(),
        message_id: None,
        author_id: member.id().to_string(),
        text,
        excerpt: kept,
        target_id: None,
        is_exempt,
        is_counted: false,
        at: Utc::now().timestamp_millis(),
    };
    queue::add(engine, job).await;
    Ok(())
}

async fn was_noticed(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    excerpt: &str,
) -> Result<bool, DbErr> {
    let noticed = search!(Entity =>
        GuildId eq guild_id,
        AuthorId eq user_id,
        Source eq "NICKNAME",
        Excerpt eq excerpt,
    );
    Ok(noticed.first(db).await?.is_some())
}
