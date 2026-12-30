//! What is done of each message once its turn comes: scored, counted, then judged.
//!
//! AegisAI out of reach, an obvious insult isn't let through: the banned words of the
//! server take over, and the staff decides.
// Bot: aegisProcessor.ts.
use std::fmt;

use runique::prelude::*;

use super::{
    api::{self, Models, Notes, Unscored},
    banned_words,
    found::Found,
    queue::{Job, Purpose, Source},
    raised::{conflict, distress, harassment},
    scoring::{score, topics},
    settings::{self, Settings},
    signals::{self, Decision},
    statistics, tickets,
    toxic::{self, Judged},
};
use base_discord::{DiscordError, server_content::server};
use base_web::response::Failure;
use guild_core::language;

/// Seen by the staff of every server, in this language only.
const EXEMPT: &str = "Membre exempté (administrateur, rôle ou salon exempté) : pas d'action automatique, à toi de trancher.";

/// Only what AegisAI learns from.
const TO_LEARN: Models = Models {
    toxicity: true,
    emotion: false,
};

/// Why a message is to be tried again.
#[derive(Debug)]
pub enum Undone {
    Unscored(Unscored),
    Failed(Failure),
}

impl fmt::Display for Undone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unscored(why) => why.fmt(f),
            Self::Failed(Failure::Db(error)) => write!(f, "base : {error}"),
            Self::Failed(Failure::Discord(error)) => write!(f, "Discord : {error}"),
            Self::Failed(Failure::Refused(status, why)) => write!(f, "{status} : {why}"),
        }
    }
}

impl From<Unscored> for Undone {
    fn from(why: Unscored) -> Self {
        Self::Unscored(why)
    }
}

impl From<DbErr> for Undone {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.into())
    }
}

impl From<DiscordError> for Undone {
    fn from(error: DiscordError) -> Self {
        Self::Failed(error.into())
    }
}

impl From<Failure> for Undone {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

pub async fn process(engine: &AEngine, job: &Job) -> Result<(), Undone> {
    let db = &engine.db;
    let guild_id = job.guild_id.as_str();
    // Read again: the server may have changed its mind while the message waited.
    let Some(settings) = settings::to_send(db, guild_id).await? else {
        return Ok(());
    };
    if !api::is_set() {
        return Ok(());
    }
    // Better late than lost.
    tokio::time::sleep(api::retry_in()).await;

    let enough = settings.auto_threshold;
    if job.purpose == Purpose::Training {
        if settings.shares_messages() {
            score(&job.text, true, enough, TO_LEARN).await?;
        }
        return Ok(());
    }
    if !settings.enabled {
        // Off, but its messages are shared: nothing else is done of them.
        if let Err(why) = score(&job.text, settings.shares_messages(), enough, TO_LEARN).await {
            tell(&why, guild_id, "message non partagé avec AegisAI");
        }
        return Ok(());
    }
    if job.purpose == Purpose::Past {
        let shares = settings.shares_messages();
        let notes = score(&job.text, shares, enough, settings.models()).await?;
        count(engine, job, notes, &settings);
        return Ok(());
    }

    // The emotion of a nickname or of a correction says nothing of the channel.
    let is_message = job.source == Source::Message;
    let models = Models {
        emotion: settings.analyze_emotions && is_message,
        ..settings.models()
    };
    let mut has_banned_word = false;
    let scored = score(&job.text, settings.shares_messages(), enough, models).await;
    let notes = match scored {
        Ok(notes) => notes,
        Err(why) => {
            tell(&why, guild_id, "message non analysé par AegisAI");
            if settings.analyze_toxicity {
                has_banned_word = banned_words::are_in(db, guild_id, &job.text).await?;
            }
            Notes::default()
        }
    };
    if (*server::server(guild_id).await?).is_none() {
        return Ok(());
    }
    let found = Found {
        db,
        job,
        settings: &settings,
        lang: language::spoken_on(db, guild_id).await,
    };
    if let Some(judged) = judge(job, notes, has_banned_word, &settings) {
        toxic::handle(&found, judged).await?;
    }
    // Counted once nothing can start the message again any more.
    count(engine, job, notes, &settings);
    if is_message && let Err(error) = follow(&found, notes).await {
        tracing::error!(?error, guild_id, "signaux AegisAI en échec");
    }
    Ok(())
}

fn tell(why: &Unscored, guild_id: &str, what: &'static str) {
    if matches!(why, Unscored::Failed(_)) {
        tracing::warn!(%why, guild_id, "{what}");
    }
}

fn count(engine: &AEngine, job: &Job, notes: Notes, settings: &Settings) {
    if !job.is_counted || job.source != Source::Message {
        return;
    }
    if notes.toxicity.is_some() || notes.emotion.is_some() {
        statistics::add_message(engine, job, notes, settings);
    }
    if settings.analyze_topics {
        topics::follow(engine, job);
    }
}

/// `None` for a message nobody has to look at.
fn judge(job: &Job, notes: Notes, has_banned_word: bool, settings: &Settings) -> Option<Judged> {
    let is_late = job.is_late();
    let decision = match notes.toxicity {
        Some(toxicity) => signals::decision(toxicity, settings, is_late || job.is_exempt),
        None if has_banned_word => Decision::Review,
        None => Decision::Nothing,
    };
    if decision == Decision::Nothing {
        return None;
    }
    let would_act = |toxicity| signals::decision(toxicity, settings, false) == Decision::Act;
    let is_spared = job.is_exempt && notes.toxicity.is_some_and(would_act);
    Some(Judged {
        notes,
        is_late,
        acts_alone: decision == Decision::Act,
        note: is_spared.then(|| EXEMPT.to_string()),
    })
}

/// What the message tells with those before it.
async fn follow(found: &Found<'_>, notes: Notes) -> Result<(), Failure> {
    let (job, settings) = (found.job, found.settings);
    let Notes { toxicity, emotion } = notes;
    let now = Utc::now().timestamp_millis();
    let (guild_id, author_id) = (&job.guild_id, &job.author_id);

    if settings.harassment_enabled
        && signals::is_toxic(toxicity, settings)
        && let Some(target_id) = job.target_id.as_deref().filter(|id| id != author_id)
    {
        let pair = format!("{guild_id}:{author_id}>{target_id}");
        match signals::repeated_targeting(pair, now, settings) {
            Some(count) => harassment::raise(found, target_id, count).await?,
            None => harassment::look_further(found, target_id).await?,
        }
    }
    if settings.conflict_enabled && signals::is_heated(toxicity, emotion, settings) {
        let channel = format!("{guild_id}:{}", job.channel_id);
        if let Some((authors, count)) = signals::rising_tone(channel, author_id, now, settings) {
            conflict::raise(found, &authors, count).await?;
        }
    }
    let is_in_distress = signals::is_distress(toxicity, emotion, settings);
    if settings.distress_enabled
        && is_in_distress
        && let Some(felt) = emotion
        && signals::may_tell_distress(format!("{guild_id}:{author_id}"), now, settings)
    {
        distress::raise(found, felt, toxicity).await?;
    }
    if settings.analyze_tickets {
        tickets::follow_mood(found.db, job, settings, notes, is_in_distress).await?;
    }
    Ok(())
}
