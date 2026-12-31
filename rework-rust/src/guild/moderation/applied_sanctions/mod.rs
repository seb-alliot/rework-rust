//! Giving a sanction to a member, and lifting it: on Discord, in the member's
//! record, for their linked accounts and in the messages it sends.
//!
//! Who asks is checked by the caller, with [`rank`]; the bot's own rights are
//! checked here, before anything is written.
// Bot: sanctionService.ts, `register…Sanction`.
pub mod by_filter;
pub mod by_hand;
pub mod cleanup;
pub mod duration;
pub mod ends;
mod follow_ups;
pub mod jail;
pub mod linked_accounts;
pub mod rank;
mod record;
pub mod revoked;
pub mod softban;
pub mod warnings;

use runique::chrono::TimeDelta;
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use base_database::db::now;
use base_discord::{
    members::sanctions,
    rights::reach::BotReach,
    server_content::server::{self, Member, User},
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::sanction::{self, SanctionType};
use guild_core::{access::InGuild, language, network::data_server_of};

pub use follow_ups::report::duration_label;
pub(crate) use follow_ups::report::{asked_for as reports_asked_for, is_bot};
pub use jail::Source;

/// Discord silences for twenty-eight days at the most: the bot renews a longer one,
/// a minute before it ends.
const LONGEST_TIMEOUT: TimeDelta = TimeDelta::days(27);
const RENEWED_BEFORE: TimeDelta = TimeDelta::minutes(1);
/// The part of a reason Discord's journal keeps, the name of the moderator after it.
const LONGEST_REASON: usize = 350;

/// An account, with the name it is written under.
#[derive(Clone, Debug)]
pub struct Person {
    pub id: String,
    pub tag: String,
}

impl Person {
    pub fn new(id: impl Into<String>, tag: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tag: tag.into(),
        }
    }

    /// The bot itself, for what it does without anybody asking.
    pub async fn bot() -> Result<Self, Failure> {
        let id = server::bot_id().await?;
        let account = server::ask_user(&id).await?;
        let tag = account.as_ref().map_or_else(|| id.clone(), User::tag);
        Ok(Self { id, tag })
    }

    fn named(&self) -> String {
        format!("{} ({})", self.tag, self.id)
    }
}

impl From<&Member> for Person {
    fn from(member: &Member) -> Self {
        Self::new(member.id(), member.user.tag())
    }
}

/// Who works on the dashboard.
impl From<&InGuild> for Person {
    fn from(member: &InGuild) -> Self {
        let session = &member.session;
        Self::new(session.user_id.as_str(), session.username.as_str())
    }
}

/// What is done to the member.
#[derive(Clone, Copy, Debug)]
pub enum Deed {
    /// From 0, a reminder, to 3; 1 when it isn't said.
    Warn {
        weight: Option<i32>,
    },
    Kick,
    /// For good without a duration.
    Ban {
        lasts: Option<TimeDelta>,
        erased_seconds: u32,
    },
    /// Banned then let back in, to remove what they wrote.
    Softban {
        erased_seconds: u32,
    },
    TimeOut {
        lasts: TimeDelta,
    },
    /// Until somebody lifts it without a duration.
    Jail {
        lasts: Option<TimeDelta>,
        source: Source,
    },
}

/// How far a sanction goes beyond the member.
#[derive(Clone, Copy, Debug)]
pub enum Reach<'a> {
    /// The member alone, and the staff who follow them.
    Member,
    /// Their linked accounts, the servers that share their sanctions, and the message
    /// that tells the member how to contest it.
    Everywhere,
    /// The copy of the group's sanction, which goes no further.
    Copy { group_id: Option<&'a str> },
}

impl Reach<'_> {
    fn is_copy(self) -> bool {
        matches!(self, Self::Copy { .. })
    }
}

/// Who sanctions whom, and why.
#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    pub guild_id: &'a str,
    pub target: &'a Person,
    pub moderator: &'a Person,
    pub reason: &'a str,
    /// What Discord's own journal keeps, when it isn't the reason with the moderator.
    pub reason_on_discord: Option<&'a str>,
    /// Addresses.
    pub evidence_links: &'a [String],
    pub reach: Reach<'a>,
}

/// Does `deed` on Discord, then writes it in the member's record with all that
/// follows. `None` when Discord did it but the record couldn't be written. The same
/// sanction, asked for again within thirty seconds, is given back as it is.
pub async fn apply(
    db: &ADb,
    order: Order<'_>,
    deed: Deed,
) -> Result<Option<sanction::Model>, Failure> {
    let data_id = data_server_of(db, order.guild_id, sanction::Entity).await;
    let lang = language::spoken_on(db, order.guild_id).await;
    let kind = record::kind_of(deed);
    let (guild_id, user_id) = (order.guild_id, order.target.id.as_str());
    let reason = order
        .reason_on_discord
        .map_or_else(|| on_discord(order, lang), str::to_string);

    // A silence or a quarantine asked for twice would last longer than said.
    if matches!(
        deed,
        Deed::Warn { .. } | Deed::TimeOut { .. } | Deed::Jail { .. }
    ) && let Some(given) = record::just_given(db, &data_id, order, &kind).await?
    {
        return Ok(Some(given));
    }
    match deed {
        Deed::Warn { .. } => {
            let given = record::write(db, &data_id, order, deed).await?;
            follow_ups::follow(db, &data_id, order, deed, &given).await;
            return Ok(Some(given));
        }
        Deed::Kick => sanctions::kick(guild_id, user_id, &reason).await?,
        Deed::Ban { erased_seconds, .. } => {
            sanctions::ban(guild_id, user_id, erased_seconds, &reason).await?;
        }
        Deed::Softban { erased_seconds } => {
            sanctions::ban(guild_id, user_id, erased_seconds, &reason).await?;
            if let Err(error) = sanctions::unban(guild_id, user_id, &reason).await {
                tracing::error!(%error, guild_id, user_id, "membre resté banni après un softban");
            }
        }
        Deed::TimeOut { lasts } => {
            silence(guild_id, user_id, lasts, &reason).await?;
        }
        Deed::Jail { lasts, source } => {
            let entry = jail::Entry {
                source,
                reason: order.reason,
                release_at: lasts.map(|lasts| now() + lasts),
                reason_on_discord: &reason,
            };
            jail::imprison(db, guild_id, &data_id, user_id, entry, lang).await?;
        }
    }
    Ok(record_done(db, &data_id, order, deed, &kind).await)
}

/// Writes in the record what Discord already did: failing to doesn't undo it.
async fn record_done(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    deed: Deed,
    kind: &SanctionType,
) -> Option<sanction::Model> {
    let written = async {
        if let Some(given) = record::just_given(db, data_id, order, kind).await? {
            return Ok((given, false));
        }
        let given = record::write(db, data_id, order, deed).await?;
        Ok::<_, DbErr>((given, true))
    };
    match written.await {
        Ok((given, is_new)) => {
            if is_new {
                follow_ups::follow(db, data_id, order, deed, &given).await;
            }
            Some(given)
        }
        Err(error) => {
            let (guild_id, target) = (order.guild_id, &order.target.id);
            tracing::error!(%error, guild_id, target, "sanction appliquée mais non enregistrée");
            None
        }
    }
}

async fn silence(
    guild_id: &str,
    user_id: &str,
    lasts: TimeDelta,
    reason: &str,
) -> Result<(), Failure> {
    let target = server::ask_member(guild_id, user_id).await?;
    let reach = BotReach::on(guild_id).await?;
    if !target.is_some_and(|target| reach.may_time_out(&target)) {
        let why = t("bot.b1_cannot_timeout_member");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let first = Ord::max(Ord::min(lasts, LONGEST_TIMEOUT), TimeDelta::seconds(1));
    sanctions::time_out(guild_id, user_id, Some(now() + first), reason).await?;
    Ok(())
}

/// When the bot has to come back to a silence: before the part Discord took ends.
fn renewed_at(from: NaiveDateTime, lasts: TimeDelta) -> NaiveDateTime {
    let next = from + Ord::min(lasts, LONGEST_TIMEOUT) - RENEWED_BEFORE;
    if next <= from {
        from + TimeDelta::seconds(1)
    } else {
        next
    }
}

fn on_discord(order: Order<'_>, lang: Lang) -> String {
    let reason = cut_text(order.reason.trim(), LONGEST_REASON);
    lang.get("bot.y5_sanctionService_action_reason")
        .replace("{reason}", reason)
        .replace("{moderator}", &order.moderator.tag)
}
