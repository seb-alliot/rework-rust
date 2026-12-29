//! `POST /members/{user_id}/actions`: a warning, a kick, a silence or a ban given from
//! the file of a member, or a proof of identity asked to them; and a role given to
//! several members at once.
// Bot: members.ts.
mod asked_proof;
pub mod bulk_roles;

use runique::chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    rights::reach::BotReach,
    server_content::server::{self, Member, User},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::text};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    journal,
};
use guild_moderation::{
    applied_sanctions::{
        Deed, Order, Person, Reach, apply,
        rank::{self, Checked},
    },
    ban_appeals::contest_notice::tell_before_ban,
};

const MEMBERS: &str = "members";
const JOURNAL: &str = "Sanctions";
const USUAL_REASON: &str = "Action lancée depuis le profil membre.";

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Refuses who doesn't moderate the members of the server.
async fn check(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let access = &member.access;
    let is_allowed = access.can_moderate()
        && (access.can_manage_settings() || {
            let sections = Sections::of_any_module(db, member).await?;
            sections.rights(MEMBERS).can_configure || sections.may_moderate(MEMBERS, true)
        });
    if is_allowed {
        return Ok(());
    }
    Err(refused(
        StatusCode::FORBIDDEN,
        "api.member_action_forbidden",
    ))
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, user_id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let done = act(&engine, &member, &user_id, &sent).await?;
    Ok(Json(done).into_response())
}

/// Does what `sent` asks for (`type`, `reason`, `durationMs`) to the member, and gives
/// what the route answers.
pub async fn act(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
    sent: &Value,
) -> Result<Value, Failure> {
    let db = &engine.db;
    check(db, member).await?;
    // The page of the members marks some identifiers.
    let user_id = user_id.strip_prefix('!').unwrap_or(user_id);
    if !is_discord_id(user_id) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.member_identifier_invalid",
        ));
    }
    let asked = Asked::in_body(sent)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.member_action_unknown"))?;
    let reason = match text(sent.get("reason")) {
        "" => USUAL_REASON,
        reason => reason,
    };
    let checked = rank::check(&member.guild_id, &member.session.user_id, user_id).await?;
    let acting = Acting {
        engine,
        member,
        target: named(user_id, checked.target.as_ref()).await,
        moderator: Person::from(member),
        checked: &checked,
        reason,
    };
    let done = match asked {
        Asked::Proof => asked_proof::ask(&acting).await,
        Asked::Warn => acting.warn().await,
        Asked::Kick => acting.kick().await,
        Asked::TimeOut => acting.time_out(&sent["durationMs"]).await,
        Asked::Ban => acting.ban().await,
    }?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(done)
}

enum Asked {
    Warn,
    Kick,
    TimeOut,
    Ban,
    Proof,
}

impl Asked {
    fn in_body(sent: &Value) -> Option<Self> {
        Some(match sent["type"].as_str()? {
            "WARN" => Self::Warn,
            "KICK" => Self::Kick,
            "TIMEOUT" => Self::TimeOut,
            "BAN" => Self::Ban,
            "REQUEST_VERIFICATION" => Self::Proof,
            _ => return None,
        })
    }
}

/// The account, by its name even once it left the server.
async fn named(user_id: &str, target: Option<&Member>) -> Person {
    if let Some(target) = target {
        return Person::from(target);
    }
    let account = server::ask_user(user_id).await.ok().flatten();
    let unknown = || format!("Utilisateur {user_id}");
    Person::new(user_id, account.as_ref().map_or_else(unknown, User::tag))
}

/// What is about to be done, once the ranks are checked.
struct Acting<'a> {
    engine: &'a AEngine,
    member: &'a InGuild,
    target: Person,
    moderator: Person,
    checked: &'a Checked,
    reason: &'a str,
}

/// How a sanction is written once given.
struct Kept<'a> {
    action: &'a str,
    /// The start of the line of the journal.
    said: String,
    told: &'static str,
}

impl Acting<'_> {
    async fn warn(&self) -> Result<Value, Failure> {
        let kept = Kept {
            action: "Warn depuis le profil membre",
            said: format!("Warn appliqué à {}", self.named_target()),
            told: live_updates::MEMBER_WARNED,
        };
        self.give(Deed::Warn { weight: None }, None, kept).await
    }

    async fn kick(&self) -> Result<Value, Failure> {
        let target = self.present("api.member_action_kick_absent")?;
        if !self.reach().await?.may_kick(target) {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.member_action_kick_refused",
            ));
        }
        let kept = Kept {
            action: "Kick depuis le profil membre",
            said: format!("Kick appliqué à {}", self.named_target()),
            told: live_updates::MEMBER_KICKED,
        };
        let on_discord = self.reason_on_discord();
        self.give(Deed::Kick, Some(&on_discord), kept).await
    }

    async fn time_out(&self, lasts: &Value) -> Result<Value, Failure> {
        let target = self.present("api.member_action_timeout_absent")?;
        if !self.reach().await?.may_time_out(target) {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.member_action_timeout_refused",
            ));
        }
        let lasts = duration(lasts).ok_or_else(|| {
            refused(
                StatusCode::BAD_REQUEST,
                "api.member_action_duration_invalid",
            )
        })?;
        let kept = Kept {
            action: "Timeout depuis le profil membre",
            said: format!(
                "Timeout appliqué à {} pour {}s",
                self.named_target(),
                lasts.num_seconds()
            ),
            told: live_updates::MEMBER_TIMED_OUT,
        };
        self.give(Deed::TimeOut { lasts }, None, kept).await
    }

    async fn ban(&self) -> Result<Value, Failure> {
        let reach = self.reach().await?;
        let is_refused = |target| !reach.may_ban(target);
        if self.checked.target.as_ref().is_some_and(is_refused) {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.member_action_ban_refused",
            ));
        }
        let (db, guild_id) = (&self.engine.db, &self.member.guild_id);
        if let Err(error) = tell_before_ban(db, guild_id, &self.target.id).await {
            tracing::warn!(%error, guild_id, "membre banni sans savoir comment contester");
        }
        let kept = Kept {
            action: "Ban depuis le profil membre",
            said: format!("Ban appliqué à {}", self.named_target()),
            told: live_updates::MEMBER_BANNED,
        };
        let deed = Deed::Ban {
            lasts: None,
            erased_seconds: 0,
        };
        let on_discord = self.reason_on_discord();
        self.give(deed, Some(&on_discord), kept).await
    }

    /// The member, who has to be on the server.
    fn present(&self, why: &str) -> Result<&Member, Failure> {
        let target = self.checked.target.as_ref();
        target.ok_or_else(|| refused(StatusCode::NOT_FOUND, why))
    }

    async fn reach(&self) -> Result<BotReach, Failure> {
        Ok(BotReach::on(&self.member.guild_id).await?)
    }

    fn named_target(&self) -> String {
        format!("{} ({})", self.target.tag, self.target.id)
    }

    fn reason_on_discord(&self) -> String {
        format!("{} | Modération: {}", self.reason, self.moderator.tag)
    }

    async fn give(
        &self,
        deed: Deed,
        reason_on_discord: Option<&str>,
        kept: Kept<'_>,
    ) -> Result<Value, Failure> {
        let (db, guild_id) = (&self.engine.db, self.member.guild_id.as_str());
        let order = Order {
            guild_id,
            target: &self.target,
            moderator: &self.moderator,
            reason: self.reason,
            reason_on_discord,
            evidence_links: &[],
            reach: Reach::Member,
        };
        let given = apply(db, order, deed).await?;
        let details = format!("{}. Raison: {}", kept.said, self.reason);
        journal::note_by_hand(db, self.member, JOURNAL, kept.action, &details).await;
        tell_pages(guild_id, kept.told);
        Ok(match given {
            Some(given) => json!({ "ok": true, "sanctionId": given.id }),
            // Done on Discord: asking again would do it twice.
            None => json!({ "ok": true, "sanctionId": null, "recordFailed": true }),
        })
    }
}

/// A duration in milliseconds, that a sanction can keep in seconds.
fn duration(sent: &Value) -> Option<TimeDelta> {
    let written = sent.as_str().and_then(|sent| sent.trim().parse().ok());
    let milliseconds = sent.as_f64().or(written)?;
    let is_kept = milliseconds >= 1.0 && milliseconds / 1000.0 <= f64::from(i32::MAX);
    is_kept
        .then(|| TimeDelta::try_milliseconds(milliseconds as i64))
        .flatten()
}
