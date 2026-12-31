//! Who may stay among those who join: the server closed, the raid mode that kicks, the raids
//! noticed by how many come at once, and the accounts too recent.
//!
//! Several listeners follow an arrival. The checks are made once for all of them, by the
//! first to ask: none waits for another one that has yet to begin.
// Bot: joinAdmissionService.ts.
mod account_age;
mod closed;
mod raid_detection;
mod verdicts;

use runique::{prelude::*, translation::Lang};

use crate::emergency::raid_log;
use base_discord::server_content::server::Member;
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_protection::raid_protection_config::{Entity, Model};
use guild_moderation::bot_texts::said;
use member_notifications::{
    kinds::{JOIN_BLOCKED, Severity},
    sending::{Notice, send_and_see},
};

pub use raid_detection::forget as forget_recent;
pub use verdicts::{on as verdict_on, was_refused};

/// Whether who arrives stays; `false` once they are kicked, banned or in quarantine. What
/// can't be checked lets them in: a failure must not leave a whole server without welcome.
pub async fn admitted(engine: &AEngine, guild_id: &str, member: &Member) -> bool {
    let joined_at = member.joined_at.as_deref().and_then(date_in);
    let joined_ms = joined_at.map(|at| at.and_utc().timestamp_millis());
    let verdict = verdicts::of(guild_id, member.id(), joined_ms);
    *verdict
        .get_or_init(|| Box::pin(check(engine, guild_id, member)))
        .await
}

async fn check(engine: &AEngine, guild_id: &str, member: &Member) -> bool {
    let is_refused = match is_refused(engine, guild_id, member).await {
        Ok(is_refused) => is_refused,
        Err(failure) => {
            let user_id = member.id();
            tracing::error!(?failure, guild_id, user_id, "contrôles d'arrivée en échec");
            false
        }
    };
    if is_refused {
        raid_log::count_refusal(&engine.db, guild_id).await;
    }
    !is_refused
}

async fn is_refused(engine: &AEngine, guild_id: &str, member: &Member) -> Result<bool, Failure> {
    let db = &engine.db;
    let settings: Option<Model> = search!(Entity => GuildId eq guild_id).first(db).await?;
    let Some(settings) = settings else {
        return Ok(false);
    };
    if closed::turn_away(db, &settings, member).await? {
        return Ok(true);
    }
    // Before the age of the account: those it turns away are part of the raid too.
    raid_detection::follow(engine, &settings).await?;
    account_age::turn_away(db, &settings, member).await
}

/// Tells the member why they can't come in, before they are out of the bot's reach.
pub async fn tell_refused(db: &ADb, guild_id: &str, user_id: &str, message: &str, lang: Lang) {
    let notice = Notice {
        guild_id,
        user_id,
        kind: &JOIN_BLOCKED,
        title: &said(lang, "ntf_join_blocked_title", &[]),
        message,
        severity: Severity::Warning,
        link: None,
        actor_id: None,
        data: None,
    };
    if let Err(error) = send_and_see(db, notice).await {
        tracing::warn!(%error, guild_id, user_id, "refus d'arrivée non annoncé au membre");
    }
}
