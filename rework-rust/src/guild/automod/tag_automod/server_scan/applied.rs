//! Doing to a member what was decided about their tag, and keeping it in the journal of
//! the tags.
// Bot: tagAutomodService.ts, `applyTagHit`.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang};

use super::decision::{Hit, Settings, known_action};
use base_database::db::{now, read_column};
use base_discord::{
    members::roles,
    requests::messages::{Message, tell},
    rights::{permissions::ADMINISTRATOR, reach::BotReach},
    server_content::server::{Member, Server},
};
use base_web::response::Failure;
use entities_measures::discord_external_guild as known_server;
use entities_protection::tag_automod_event as event;
use guild_core::network::data_server;
use guild_tickets::cycle::{Actor, opening::open_usual};

/// The member is gone: nothing comes next.
const LAST_ACTIONS: [&str; 3] = ["KICK", "SOFTBAN", "BAN"];
/// A ticket isn't opened again meanwhile.
const TICKET_HOURS: i64 = 24;

/// What becomes of a decision.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Applied,
    /// Test mode: only written down.
    Tested,
    /// Applied, and something harsher comes if the tag stays.
    Pending,
    Failed,
    Skipped,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "APPLIED",
            Self::Tested => "DRY_RUN",
            Self::Pending => "PENDING",
            Self::Failed => "FAILED",
            Self::Skipped => "SKIPPED",
        }
    }
}

/// What comes when the tag is still there after a while.
#[derive(Clone, Copy)]
pub(super) struct Escalation {
    pub after_min: i32,
    pub action: &'static str,
    pub duration_min: Option<i32>,
}

/// The server a decision is applied on.
pub(super) struct Deciding<'a> {
    pub engine: &'a AEngine,
    pub settings: &'a Settings,
    pub server: &'a Server,
    pub lang: Lang,
}

/// A tag as the texts name it.
pub(super) struct Worn<'a> {
    pub server_id: &'a str,
    pub tag: &'a str,
    /// The name of its server, when Kotbo knows it.
    pub server_name: Option<String>,
}

impl Deciding<'_> {
    /// Applies `hit`, writes it down and tells the staff. What fails is kept as such.
    pub async fn apply(&self, member: &Member, (server_id, tag): (&str, &str), hit: &Hit) {
        let (guild_id, user_id) = (self.server.id(), member.id());
        let db = &self.engine.db;
        let named = read_column::<known_server::Entity, Option<String>>(
            db,
            known_server::Column::Name,
            (known_server::Column::GuildId, server_id),
        );
        let worn = Worn {
            server_id,
            tag,
            server_name: named
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, server_id, "nom du serveur d'un tag non lu");
                    None
                })
                .flatten(),
        };
        let escalation = escalation_of(hit);
        let outcome = if self.settings.config.test_mode {
            Outcome::Tested
        } else {
            match self.act(member, &worn, hit).await {
                Ok(Outcome::Applied) if escalation.is_some() => Outcome::Pending,
                Ok(outcome) => outcome,
                Err(error) => {
                    let action = hit.action;
                    tracing::warn!(
                        ?error,
                        guild_id,
                        user_id,
                        action,
                        "action sur un tag impossible"
                    );
                    Outcome::Failed
                }
            }
        };
        if let Err(error) = self
            .write_down(member, &worn, hit, outcome, escalation)
            .await
        {
            tracing::error!(%error, guild_id, user_id, "décision sur un tag non enregistrée");
        }
        self.tell_staff(member, &worn, hit, outcome, escalation)
            .await;
    }

    async fn act(&self, member: &Member, worn: &Worn<'_>, hit: &Hit) -> Result<Outcome, Failure> {
        let guild_id = self.server.id();
        let written = hit.rule.as_ref().and_then(|rule| rule.message.as_deref());
        let text = |usual: &str| {
            let usual = self.lang.get(usual);
            self.filled(
                written.filter(|text| !text.is_empty()).unwrap_or(&usual),
                member,
                worn,
                hit,
            )
        };
        match hit.action {
            "ALERT" => {}
            "DM" => {
                let message = Message::text(text("defaults.tag_private_message"));
                // Many don't take private messages: nothing went wrong.
                if let Err(error) = tell(member.id(), message, &self.server.name).await {
                    tracing::debug!(?error, guild_id, "message privé sur un tag non reçu");
                }
            }
            "TICKET" => {
                if self.has_recent_ticket(member.id()).await? {
                    return Ok(Outcome::Skipped);
                }
                let user = Actor {
                    id: member.id(),
                    username: &member.user.username,
                };
                let reason = self.lang.format("defaults.tag_ticket_reason", &[worn.tag]);
                let description = text("defaults.tag_ticket_message");
                let opened = open_usual(self.engine, guild_id, user, (&reason, &description));
                if let Err(why) = opened.await {
                    tracing::warn!(%why, guild_id, "ticket sur un tag non ouvert");
                    return Ok(Outcome::Failed);
                }
            }
            "ROLE" => {
                let role_id = hit.rule.as_ref().and_then(|rule| rule.role_id.as_deref());
                let Some(role_id) = role_id else {
                    return Ok(Outcome::Failed);
                };
                // A rule is no way around the Admin Lock.
                let is_admin = |role_id: &str| {
                    let mut roles = self.server.roles.iter();
                    roles.any(|role| role.id == role_id && role.grants(ADMINISTRATOR))
                };
                if is_admin(role_id) || !BotReach::on(guild_id).await?.may_give(role_id) {
                    return Ok(Outcome::Failed);
                }
                roles::give(guild_id, member.id(), role_id, &self.reason(worn, hit)).await?;
            }
            _ => return self.sanction(member, worn, hit).await,
        }
        Ok(Outcome::Applied)
    }

    pub fn reason(&self, worn: &Worn<'_>, hit: &Hit) -> String {
        let label = self.action_label(hit.action, hit.duration_min);
        self.lang
            .format("defaults.tag_reason", &[label.as_str(), worn.tag])
    }

    async fn has_recent_ticket(&self, user_id: &str) -> Result<bool, DbErr> {
        let db = &self.engine.db;
        let data_id = data_server(db, self.server.id()).await;
        let since = now() - TimeDelta::hours(TICKET_HOURS);
        let tickets = search!(event::Entity =>
            GuildId eq data_id.as_str(),
            UserId eq user_id,
            Action eq "TICKET",
            Status in (["APPLIED", "PENDING"]),
            CreatedAt gte since)
        .count(db)
        .await?;
        Ok(tickets > 0)
    }

    async fn write_down(
        &self,
        member: &Member,
        worn: &Worn<'_>,
        hit: &Hit,
        outcome: Outcome,
        escalation: Option<Escalation>,
    ) -> Result<(), DbErr> {
        let db = &self.engine.db;
        let due_at = escalation
            .filter(|_| outcome == Outcome::Pending)
            .map(|next| now() + TimeDelta::minutes(next.after_min.into()));
        let row = event::ActiveModel {
            guild_id: Set(data_server(db, self.server.id()).await),
            user_id: Set(member.id().to_string()),
            user_tag: Set(Some(member.user.tag())),
            tag_guild_id: Set(Some(worn.server_id.to_string())),
            tag: Set(Some(worn.tag.to_string())),
            trigger: Set("RESCAN".to_string()),
            rule_id: Set(hit.rule.as_ref().map(|rule| rule.id.clone())),
            action: Set(hit.action.to_string()),
            status: Set(outcome.as_str().to_string()),
            detail: Set(hit.rule.as_ref().map(|rule| rule.name.clone())),
            due_at: Set(due_at),
            escalate_action: Set(escalation.map(|next| next.action.to_string())),
            escalate_duration_min: Set(escalation.and_then(|next| next.duration_min)),
            ..Default::default()
        };
        row.insert(db).await.map(|_| ())
    }
}

fn escalation_of(hit: &Hit) -> Option<Escalation> {
    let rule = hit.rule.as_ref()?;
    if LAST_ACTIONS.contains(&hit.action) {
        return None;
    }
    Some(Escalation {
        after_min: rule.escalate_after_min.filter(|minutes| *minutes > 0)?,
        action: known_action(rule.escalate_action.as_deref()?),
        duration_min: rule.escalate_duration_min,
    })
}
