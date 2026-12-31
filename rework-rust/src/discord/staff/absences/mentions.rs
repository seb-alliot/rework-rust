//! Whoever mentions someone away, or answers them, is told of it
//! (`apps/bot/src/events/absenceMentionEvents.ts`).
use std::{sync::Mutex, time::Instant};

use runique::{prelude::*, sea_orm::Condition, translation::Lang};
use twilight_model::{channel::Message as Posted, gateway::event::Event};

use base_database::db::now;
use base_discord::requests::messages::{Embed, Message, post};
use base_locks::LockAnyway;
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
    screens::panels::WARNING,
    server::servers::team_server,
};
use entities_team::{staff_absence as absence, staff_member as staff};
use guild_core::{language, network::data_server};

use crate::ending::OPEN;

/// How long the same author isn't told again of the same person.
const TOLD_FOR: Duration = Duration::from_secs(3600);

/// The server, who is away, and who was told.
type Pair = (String, String, String);

static TOLD: LazyLock<Mutex<HashMap<Pair, Instant>>> = LazyLock::new(Mutex::default);

fn was_told(pair: &Pair) -> bool {
    let told = TOLD.lock_anyway();
    told.get(pair)
        .is_some_and(|told_at| told_at.elapsed() < TOLD_FOR)
}

/// Whether nobody else tells it: of two messages sent together, one is answered.
fn is_mine_to_tell(pair: Pair) -> bool {
    let mut told = TOLD.lock_anyway();
    told.retain(|_, told_at| told_at.elapsed() < TOLD_FOR);
    told.insert(pair, Instant::now()).is_none()
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let author_id = message.author.id.to_string();
    let pair = |away_id: &str| (guild_id.clone(), away_id.to_string(), author_id.clone());
    let mut named = people_named(message);
    named.retain(|user_id| *user_id != author_id && !was_told(&pair(user_id)));
    if named.is_empty() {
        return Ok(());
    }

    let engine = &heard.engine;
    let absences = absences_of(engine, guild_id, named).await?;
    if absences.is_empty() {
        return Ok(());
    }
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let channel_id = message.channel_id.to_string();
    for (absence, away) in absences {
        if !is_mine_to_tell(pair(&away.user_id)) {
            continue;
        }
        let notice = Message::embed(notice(lang, &absence, &away));
        if let Err(error) = post(&channel_id, &notice).await {
            tracing::debug!(%error, channel_id, "absence non signalée dans le salon");
        }
    }
    Ok(())
}

/// Those the message mentions, and whoever it answers.
fn people_named(message: &Posted) -> HashSet<String> {
    let mentioned = message.mentions.iter().map(|person| person.id);
    let answered = message
        .referenced_message
        .iter()
        .map(|answered| &answered.author);
    let answered = answered
        .filter(|author| !author.bot)
        .map(|author| author.id);
    mentioned.chain(answered).map(|id| id.to_string()).collect()
}

/// The absences under way, of those who want it told, with who is away.
async fn absences_of(
    engine: &AEngine,
    guild_id: &str,
    named: HashSet<String>,
) -> Result<Vec<(absence::Model, staff::Model)>, DbErr> {
    let db = &engine.db;
    let team_id = team_server(engine, guild_id).await?;
    let data_id = data_server(db, &team_id).await;
    let now = now();
    let is_not_over = Condition::any()
        .add(absence::Column::EndDate.gte(now))
        .add(absence::Column::IsIndefinite.eq(true));
    let absences = search!(absence::Entity =>
        GuildId eq data_id, NotifyOnMention eq true, EndedAt isnull, StartDate lte now)
    .into_select()
    .filter(absence::Column::Status.is_in(OPEN))
    .filter(is_not_over)
    .find_also_related(staff::Entity)
    .filter(staff::Column::UserId.is_in(named))
    .all(db)
    .await?;
    let with_who = |(absence, away)| Some((absence, away?));
    Ok(absences.into_iter().filter_map(with_who).collect())
}

fn notice(lang: Lang, absence: &absence::Model, away: &staff::Model) -> Embed {
    let names = [&away.display_name, &away.username, &away.user_tag];
    let name = names
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("<@{}>", away.user_id));
    let back = match absence.end_date {
        Some(end) if !absence.is_indefinite => format!("<t:{}:R>", end.and_utc().timestamp()),
        _ => said(lang, "x1_absence_indefinite"),
    };
    let kind = if absence.kind.is_empty() {
        said(lang, "x1_absence_type_default")
    } else {
        absence.kind.clone()
    };
    Embed {
        title: said(lang, "x1_absence_title"),
        description: Some(said_with(lang, "x1_absence_desc", &[("name", &name)])),
        color: WARNING,
        fields: vec![
            (said(lang, "x1_absence_type"), kind, true),
            (said(lang, "x1_absence_return"), back, true),
        ],
        footer: Some(said(lang, "x1_absence_footer")),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}
