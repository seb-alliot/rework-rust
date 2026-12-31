//! The accounts too recent for the server, turned away or held until they are old enough.
// Bot: accountAgeGuardService.ts, `handleJoinAccountAgeGuard`.
mod alert;
mod minimum;

use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang};

use super::tell_refused;
use base_database::db::now;
use base_discord::{
    rights::reach::BotReach,
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use base_writing::format::created_at_of_id;
use entities_protection::raid_protection_config::Model;
use guild_core::language;
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, Source, apply, jail},
    bot_texts::said,
};
use minimum::Minimum;

const SHORTEST: TimeDelta = TimeDelta::minutes(1);

/// What is done to them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    /// The staff is told, nothing more.
    Alert,
    Kick,
    Ban,
    /// In quarantine until the account is old enough.
    Jail,
    /// Banned until then.
    BanUntil,
}

impl Action {
    fn chosen(settings: &Model) -> Self {
        match settings.account_age_action.as_str() {
            "KICK" => Self::Kick,
            "BAN" => Self::Ban,
            "JAIL" => Self::Jail,
            "TEMPBAN" => Self::BanUntil,
            _ => Self::Alert,
        }
    }

    /// The closest the bot can do: a quarantine without its role becomes a ban until the
    /// same date, and what it has no right to do, an alert.
    async fn possible(
        self,
        db: &ADb,
        guild_id: &str,
        reach: &BotReach,
        member: &Member,
    ) -> Result<Self, Failure> {
        let mut action = self;
        if action == Self::Jail
            && (!reach.is_over(member) || !jail::is_set_up(db, guild_id).await?)
        {
            action = Self::BanUntil;
        }
        Ok(match action {
            Self::Ban | Self::BanUntil if !reach.may_ban(member) => Self::Alert,
            Self::Kick if !reach.may_kick(member) => Self::Alert,
            action => action,
        })
    }
}

/// Whether the member is turned away or held. Those the server exempts never are: a
/// legitimate account could otherwise not come in before its time.
pub(super) async fn turn_away(
    db: &ADb,
    settings: &Model,
    member: &Member,
) -> Result<bool, Failure> {
    let exempt = settings
        .account_age_whitelist
        .as_deref()
        .unwrap_or_default();
    let is_exempt = member.user.bot || exempt.iter().any(|id| id == member.id());
    let Some(minimum) = Minimum::of(settings).filter(|_| !is_exempt) else {
        return Ok(false);
    };
    let Some(created_at) = created_at_of_id(member.id()) else {
        return Ok(false);
    };
    // A minimum that goes beyond the calendar turns nobody away.
    let (Some(latest), Some(old_enough_at)) = (minimum.before(now()), minimum.after(created_at))
    else {
        return Ok(false);
    };
    if created_at <= latest {
        return Ok(false);
    }

    let guild_id = settings.guild_id.as_str();
    let reach = BotReach::on(guild_id).await?;
    let wanted = Action::chosen(settings);
    let possible = wanted.possible(db, guild_id, &reach, member).await?;
    let lang = language::spoken_on(db, guild_id).await;
    let case = Case {
        db,
        settings,
        member,
        created_at,
        old_enough_at,
        threshold: minimum.said(lang),
        lang,
    };
    let done = match case.apply(possible).await {
        Ok(()) => possible,
        Err(failure) => {
            let user_id = member.id();
            tracing::error!(
                ?failure,
                guild_id,
                user_id,
                "compte trop récent non refoulé"
            );
            Action::Alert
        }
    };
    alert::post(&case, wanted, done).await;
    Ok(done != Action::Alert)
}

/// An account too recent, and what the server asks of it.
struct Case<'a> {
    db: &'a ADb,
    settings: &'a Model,
    member: &'a Member,
    created_at: NaiveDateTime,
    old_enough_at: NaiveDateTime,
    /// The minimum, in words.
    threshold: String,
    lang: Lang,
}

impl Case<'_> {
    fn say(&self, key: &str, values: &[(&str, &str)]) -> String {
        let key = format!("y5_accountAgeGuardService_{key}");
        said(self.lang, &key, values)
    }

    /// Neither their linked accounts nor the other servers follow: banning an account
    /// declared in good faith would ban the main one with it. The alert stands for the
    /// messages to the staff, which would come by dozens during a raid.
    async fn apply(&self, action: Action) -> Result<(), Failure> {
        let left = Ord::max(self.old_enough_at - now(), SHORTEST);
        let erased_seconds = 0;
        let deed = match action {
            Action::Alert => return Ok(()),
            Action::Kick => Deed::Kick,
            Action::Ban => Deed::Ban {
                lasts: None,
                erased_seconds,
            },
            Action::BanUntil => Deed::Ban {
                lasts: Some(left),
                erased_seconds,
            },
            Action::Jail => Deed::Jail {
                lasts: Some(left),
                source: Source::AccountAge,
            },
        };
        let guild_id = self.settings.guild_id.as_str();
        let notice = self.notice(action).await?;
        tell_refused(self.db, guild_id, self.member.id(), &notice, self.lang).await;

        let is_held = action == Action::Jail;
        let reason = self.say("reason", &[("threshold", &self.threshold)]);
        let (target, moderator) = (Person::from(self.member), Person::bot().await?);
        let order = Order {
            guild_id,
            target: &target,
            moderator: &moderator,
            reason: &reason,
            reason_on_discord: (!is_held).then_some(reason.as_str()),
            evidence_links: &[],
            reach: if is_held {
                Reach::Member
            } else {
                Reach::Copy { group_id: None }
            },
        };
        apply(self.db, order, deed).await?;
        Ok(())
    }

    /// The words of the server, and when the member may come in if that day comes by itself.
    async fn notice(&self, action: Action) -> Result<String, Failure> {
        let message = self.settings.account_age_message.as_str();
        let key = match action {
            Action::Jail => "join_jail",
            Action::BanUntil => "join_tempban",
            _ => return Ok(message.to_string()),
        };
        let server = server::server(&self.settings.guild_id).await?;
        let name = (*server).as_ref().map_or("", |server| server.name.as_str());
        let when = format!("<t:{}:F>", self.old_enough_at.and_utc().timestamp());
        let values = [("message", message), ("server", name), ("when", &when)];
        Ok(self.say(key, &values))
    }
}
