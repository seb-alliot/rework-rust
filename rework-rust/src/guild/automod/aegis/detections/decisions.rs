//! What the staff decides of a detection: confirm it, which sanctions a toxic message;
//! call it a false positive, which undoes what the bot did alone; lift its slow mode.
// Bot: aegisActions.ts, `confirmDetection`, `dismissDetection`, `unslowDetection`.
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use super::{
    alert_card::{Buttons, close},
    evidence::{capture, with_excerpt},
    sanctioned::{Judged, deed_of},
};
use base_database::db::now;
use base_discord::{
    members::sanctions::time_out,
    requests::messages,
    server_content::{
        channel_changes::{self, ChannelSettings},
        channels, server,
    },
};
use base_web::response::Failure;
use entities_protection::{
    aegis_config,
    aegis_detection::{ActiveModel, Column, Entity, Model},
};
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};
use guild_core::{
    access::InGuild,
    language,
    network::{data_server, data_server_of},
};
use guild_moderation::{
    applied_sanctions::{Person, rank},
    bot_texts::said,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Confirm,
    Dismiss,
    Unslow,
}

impl Verdict {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "confirm" => Some(Self::Confirm),
            "dismiss" => Some(Self::Dismiss),
            "unslow" => Some(Self::Unslow),
            _ => None,
        }
    }

    pub(super) async fn take(self, db: &ADb, member: &InGuild, id: &str) -> Result<Model, Failure> {
        let guild_id = member.guild_id.as_str();
        let found = search!(Entity => Id eq id, GuildId eq guild_id);
        let Some(detection) = found.first(db).await? else {
            return Err(conflict("bot.y2_aa_not_found"));
        };
        let deciding = Deciding {
            db,
            guild_id,
            data_id: data_server(db, guild_id).await,
            actor: Person::from(member),
            lang: language::spoken_on(db, guild_id).await,
        };
        match self {
            Self::Confirm => deciding.confirm(detection).await,
            Self::Dismiss => deciding.dismiss(detection).await,
            Self::Unslow => deciding.unslow(detection).await,
        }
    }
}

fn conflict(why: &str) -> Failure {
    Failure::refused(StatusCode::CONFLICT, &t(why))
}

struct Deciding<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    data_id: String,
    actor: Person,
    /// The language of the server.
    lang: Lang,
}

impl Deciding<'_> {
    fn said(&self, key: &str) -> String {
        said(self.lang, key, &[])
    }

    /// A text that names who decides.
    fn by_actor(&self, key: &str) -> String {
        said(self.lang, key, &[("user", &self.actor.tag)])
    }

    /// Two moderators clicking together must not sanction twice: the first one takes
    /// the detection.
    async fn claim(&self, id: &str, from: &[&str], to: &str) -> Result<(), Failure> {
        let claimed = Entity::update_many()
            .col_expr(Column::Status, Expr::value(to))
            .col_expr(Column::ReviewedById, Expr::value(self.actor.id.as_str()))
            .col_expr(Column::ReviewedAt, Expr::value(now()))
            .filter(Column::Id.eq(id))
            .filter(Column::Status.is_in(from.iter().copied()))
            .exec(self.db)
            .await?;
        if claimed.rows_affected == 0 {
            return Err(conflict("bot.y2_aa_already_handled"));
        }
        Ok(())
    }

    async fn confirm(&self, detection: Model) -> Result<Model, Failure> {
        let is_toxic = detection.kind == "TOXIC";
        let data_id = self.data_id.as_str();
        let config = search!(aegis_config::Entity => GuildId eq data_id)
            .first(self.db)
            .await?;
        let deed = config.as_ref().and_then(deed_of);
        if is_toxic && deed.is_some() && detection.status == "PENDING" {
            rank::check(self.guild_id, &self.actor.id, &detection.author_id).await?;
        }
        self.claim(&detection.id, &["PENDING"], "CONFIRMED").await?;
        let named = |key: &str, what: &str| {
            let values = [("userId", self.actor.id.as_str()), ("what", what)];
            said(self.lang, key, &values)
        };

        let mut changes = ActiveModel {
            id: Set(detection.id.clone()),
            ..Default::default()
        };
        let mut decision = named("y2_aa_claimed_by", "");
        let excerpt = detection.excerpt.as_deref();
        if is_toxic && detection.source == "NICKNAME" {
            let reason = with_excerpt(&self.by_actor("y2_aa_reason_nick_confirmed"), excerpt);
            let judged = self.judged(&detection.author_id, &reason);
            let (done, is_renamed) = judged.replace_nickname(deed, self.lang).await;
            let mut what = vec![self.said(if is_renamed {
                "y2_aa_nick_replaced"
            } else {
                "y2_aa_nick_locked"
            })];
            if done.action.ends_with("WARN") {
                what.push(self.said("y2_aa_warning"));
            }
            if done.action.ends_with("TIMEOUT") {
                what.push(self.said("y2_aa_timeout"));
            }
            decision = named("y2_aa_confirmed", &what.join(" + "));
            changes.action = Set(done.action);
            changes.sanction_id = Set(done.sanction_id);
        } else if is_toxic {
            let reason = with_excerpt(&self.by_actor("y2_aa_reason_message_confirmed"), excerpt);
            let (channel_id, message_id) = (&detection.channel_id, detection.message_id.as_deref());
            // One noticed before proofs were kept: taken now, before the message goes.
            let evidence = match detection.evidence_url.clone() {
                Some(kept) => Some(kept),
                None => capture(self.db, self.guild_id, channel_id, message_id).await,
            };
            if let Some(message_id) = message_id {
                self.remove_message(channel_id, message_id, &reason).await;
            }
            let judged = self.judged(&detection.author_id, &reason);
            let links: Vec<String> = evidence.iter().cloned().collect();
            let done = judged.sanction(deed, &links).await;
            let what = match done.action.as_str() {
                "WARN" => "y2_aa_warning",
                "TIMEOUT" => "y2_aa_timeout",
                _ => "y2_aa_removed",
            };
            decision = named("y2_aa_confirmed", &self.said(what));
            changes.action = Set(done.action);
            changes.sanction_id = Set(done.sanction_id);
            changes.evidence_url = Set(evidence);
        }
        if !is_toxic {
            changes.action = Set(detection.action);
        }
        let decided = changes.update(self.db).await?;
        close(&decided, &decision, Buttons::Gone, self.lang).await;
        Ok(decided)
    }

    fn judged<'b>(&'b self, author_id: &'b str, reason: &'b str) -> Judged<'b> {
        Judged {
            db: self.db,
            guild_id: self.guild_id,
            author_id,
            reason,
            moderator: &self.actor,
        }
    }

    async fn remove_message(&self, channel_id: &str, message_id: &str, reason: &str) {
        let removed = async {
            if channels::is_of_server(channel_id, self.guild_id).await? {
                messages::remove(channel_id, message_id, reason).await?;
            }
            Ok::<_, Failure>(())
        };
        if let Err(error) = removed.await {
            tracing::warn!(?error, channel_id, message_id, "message toxique non retiré");
        }
    }

    async fn dismiss(&self, detection: Model) -> Result<Model, Failure> {
        self.claim(&detection.id, &["PENDING", "AUTO"], "DISMISSED")
            .await?;
        let reason = self.by_actor("y2_aa_false_positive_audit");
        let mut undone = Vec::new();
        if let Some(id) = detection.sanction_id.as_deref() {
            undone.extend(self.undo_sanction(id, &reason).await?);
        }
        if self.lift_slow_mode(&detection, &reason).await? {
            undone.push(self.said("y2_aa_slowmode_lifted"));
        }
        let decided = self.read_again(detection).await?;
        let (key, undone) = if undone.is_empty() {
            ("y2_aa_false_positive", String::new())
        } else {
            ("y2_aa_false_positive_undone", undone.join(", "))
        };
        let values = [("userId", self.actor.id.as_str()), ("undone", &undone)];
        let decision = said(self.lang, key, &values);
        close(&decided, &decision, Buttons::Gone, self.lang).await;
        Ok(decided)
    }

    /// Archives the warning, or lifts the silence; tells what was undone.
    async fn undo_sanction(&self, id: &str, reason: &str) -> Result<Option<String>, Failure> {
        let data_id = data_server_of(self.db, self.guild_id, sanction::Entity).await;
        let Some(given) = search!(sanction::Entity => Id eq id, GuildId eq data_id)
            .first(self.db)
            .await?
        else {
            return Ok(None);
        };
        let mut changed = sanction::ActiveModel {
            id: Set(given.id.clone()),
            ..Default::default()
        };
        if given.kind == SanctionType::Warn && given.archived_at.is_none() {
            let note = "Faux positif AegisAI : avertissement archivé.";
            changed.archived_at = Set(Some(now()));
            changed.archived_by_user_id = Set(Some(self.actor.id.clone()));
            changed.resolution_note = Set(Some(note.to_string()));
            changed.update(self.db).await?;
            return Ok(Some(self.said("y2_aa_warn_archived")));
        }
        if given.kind != SanctionType::Timeout || given.status != SanctionStatus::Active {
            return Ok(None);
        }
        let user_id = given.target_user_id.as_str();
        let lifted = async {
            let target = server::ask_member(self.guild_id, user_id).await?;
            if target.is_some_and(|target| target.is_silenced()) {
                time_out(self.guild_id, user_id, None, reason).await?;
            }
            Ok::<_, Failure>(())
        };
        if let Err(error) = lifted.await {
            // Still silenced: the sanction stays as it is, for the staff to lift it.
            tracing::warn!(?error, user_id, "exclusion AegisAI non levée");
            return Ok(None);
        }
        changed.status = Set(SanctionStatus::Resolved);
        changed.resolved_at = Set(Some(now()));
        changed.update(self.db).await?;
        Ok(Some(self.said("y2_aa_timeout_lifted")))
    }

    async fn unslow(&self, detection: Model) -> Result<Model, Failure> {
        let reason = self.by_actor("y2_aa_lifted_audit");
        if !self.lift_slow_mode(&detection, &reason).await? {
            return Err(conflict("bot.y2_aa_slowmode_already"));
        }
        let decided = self.read_again(detection).await?;
        let values = [("userId", self.actor.id.as_str())];
        let decision = said(self.lang, "y2_aa_slowmode_lifted_by", &values);
        close(&decided, &decision, Buttons::WithoutSlowMode, self.lang).await;
        Ok(decided)
    }

    /// Gives the channel back the wait it had, unless that was already done.
    async fn lift_slow_mode(&self, detection: &Model, reason: &str) -> Result<bool, Failure> {
        let Some(before) = detection.previous_slowmode else {
            return Ok(false);
        };
        if detection.kind != "CONFLICT" || detection.restored_at.is_some() {
            return Ok(false);
        }
        let claimed = Entity::update_many()
            .col_expr(Column::RestoredAt, Expr::value(now()))
            .filter(Column::Id.eq(detection.id.as_str()))
            .filter(Column::RestoredAt.is_null())
            .exec(self.db)
            .await?;
        if claimed.rows_affected == 0 {
            return Ok(false);
        }
        let channel_id = detection.channel_id.as_str();
        let lifted = async {
            if channels::is_of_server(channel_id, self.guild_id).await? {
                let settings = ChannelSettings {
                    seconds_between_messages: Some(u32::try_from(before).unwrap_or(0)),
                    ..Default::default()
                };
                channel_changes::edit(channel_id, &settings, reason).await?;
            }
            Ok::<_, Failure>(())
        };
        if let Err(error) = lifted.await {
            tracing::warn!(?error, channel_id, "mode lent AegisAI non levé");
        }
        Ok(true)
    }

    async fn read_again(&self, detection: Model) -> Result<Model, Failure> {
        let id = detection.id.as_str();
        let decided = search!(Entity => Id eq id).first(self.db).await?;
        Ok(decided.unwrap_or(detection))
    }
}
