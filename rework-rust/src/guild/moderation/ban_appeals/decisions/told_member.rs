//! The member told of the decision on their appeal, and what the decision changes for
//! an appeal about a ban alone.
use runique::{prelude::*, utils::aliases::ADb};

use super::{Decision, Judgement, way_back};
use crate::{
    asked_verifications::{ask, link_of},
    ban_appeals::{
        contest_notice::page_of,
        member_messages::{About, Sender},
        server_rules::ServerRules,
        staff_message::items_of,
        wording::verdicts,
    },
    bot_texts::{filled, said},
};
use base_database::db::now;
use base_discord::members::sanctions::unban;
use base_web::response::Failure;
use entities_protection::security_verification::VerificationLevel;
use entities_sanctions::{
    ban_appeal::Model,
    ban_appeal_sanction::{AppealItemOutcome, SanctionType},
    sanction::{self, SanctionStatus, SanctionType as Kind},
};

pub(super) struct Verdict<'a> {
    pub db: &'a ADb,
    pub sender: &'a Sender<'a>,
    pub rules: &'a ServerRules,
    pub appeal: &'a Model,
    pub judgement: &'a Judgement<'a>,
}

impl Verdict<'_> {
    /// Says whether the message got to the member.
    pub async fn tell(&self, data_id: &str, is_about_ban_alone: bool) -> Result<bool, Failure> {
        let is_accepted = self.judgement.decision == Decision::Accepted;
        let message = match (is_accepted, is_about_ban_alone) {
            (true, true) => self.let_back(data_id).await?,
            (true, false) => self.accepted().await?,
            (false, _) => self.denied(is_about_ban_alone).await?,
        };
        let user_id = self.appeal.user_id.as_str();
        Ok(self
            .sender
            .write(self.db, user_id, About::Appeal, &message)
            .await)
    }

    /// Lifts the ban, or asks the member to prove who they are first.
    async fn let_back(&self, data_id: &str) -> Result<String, Failure> {
        let (sender, by) = (self.sender, &self.judgement.by.tag);
        let user_id = self.appeal.user_id.as_str();
        let saved = self.rules.0.as_ref();
        let note = format!("Appel de bannissement accepté par {by}");
        if let Some(saved) = saved.filter(|saved| saved.appeal_verification) {
            let note = format!("{note} (En attente de vérification OAuth)");
            self.end_bans(data_id, &note).await?;
            let level = saved.appeal_verification_level.db_value();
            let level = level.parse().unwrap_or(VerificationLevel::High);
            let appeal_id = Some(self.appeal.id.as_str());
            let asked = ask(self.db, sender.guild_id, user_id, level, appeal_id).await?;
            let about = [("server", sender.name.as_str()), ("url", &link_of(&asked))];
            return Ok(said(sender.lang, "y6_appeal_verify_dm", &about));
        }
        let reason = said(sender.lang, "y6_appeal_accepted_by", &[("staff", by)]);
        if let Err(error) = unban(sender.guild_id, user_id, &reason).await {
            tracing::warn!(%error, user_id, "membre non débanni après son appel");
        }
        self.end_bans(data_id, &note).await?;
        let invitation = match self.invitation().await {
            Some(address) => address,
            None => said(sender.lang, "y6_appeal_invite_unavailable", &[]),
        };
        let own = self.rules.own_text(|saved| saved.accept_message.as_deref());
        let usual = sender.lang.get("bot.y6_appeal_default_accept");
        let about = [
            ("server", sender.name.as_str()),
            ("invite", &invitation),
            ("reason", self.judgement.reason.unwrap_or_default()),
        ];
        Ok(filled(own.unwrap_or(&usual), &about))
    }

    async fn end_bans(&self, data_id: &str, note: &str) -> Result<(), DbErr> {
        let ended = sanction::ActiveModel {
            status: Set(SanctionStatus::Resolved),
            resolved_at: Set(Some(now())),
            resolution_note: Set(Some(note.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        };
        sanction::Entity::update_many()
            .set(ended)
            .filter(sanction::Column::GuildId.eq(data_id))
            .filter(sanction::Column::TargetUserId.eq(self.appeal.user_id.as_str()))
            .filter(sanction::Column::Kind.eq(Kind::Ban))
            .filter(sanction::Column::Status.eq(SanctionStatus::Active))
            .exec(self.db)
            .await?;
        Ok(())
    }

    async fn invitation(&self) -> Option<String> {
        let saved = self.rules.0.as_ref();
        let chosen = saved.and_then(|saved| saved.invite_channel_id.as_deref());
        way_back::open(self.db, self.sender.guild_id, chosen).await
    }

    async fn accepted(&self) -> Result<String, Failure> {
        let (sender, lang) = (self.sender, self.sender.lang);
        let items = items_of(self.db, &self.appeal.id).await?;
        let is_ban_lifted = items.iter().any(|item| {
            matches!(
                item.sanction_type,
                SanctionType::Ban | SanctionType::TempBan
            ) && matches!(
                item.outcome,
                AppealItemOutcome::Archived | AppealItemOutcome::Deleted
            )
        });
        let mut lines = vec![
            said(
                lang,
                "y6_appeal_contest_accepted",
                &[("server", &sender.name)],
            ),
            verdicts(&items, lang),
        ];
        if let Some(note) = self.judgement.reason {
            let note = said(lang, "y6_appeal_staff_note", &[("note", note)]);
            lines.push(format!("\n{note}"));
        }
        // Without an invitation, the member has no way back.
        if is_ban_lifted && let Some(address) = self.invitation().await {
            let back = said(lang, "y6_appeal_return_invite", &[("invite", &address)]);
            lines.push(format!("\n{back}"));
        }
        lines.retain(|line| !line.is_empty());
        Ok(lines.join("\n"))
    }

    async fn denied(&self, is_about_ban_alone: bool) -> Result<String, Failure> {
        let (sender, lang) = (self.sender, self.sender.lang);
        let reason = match self.judgement.reason {
            Some(reason) => reason.to_string(),
            None => said(lang, "y6_appeal_no_reason", &[]),
        };
        let about = [
            ("server", sender.name.as_str()),
            ("reason", reason.as_str()),
            ("invite", ""),
        ];
        let mut message = if is_about_ban_alone {
            let own = self.rules.own_text(|saved| saved.deny_message.as_deref());
            let usual = lang.get("bot.y6_appeal_default_deny");
            filled(own.unwrap_or(&usual), &about)
        } else {
            let items = items_of(self.db, &self.appeal.id).await?;
            let lines = [
                said(lang, "y6_appeal_contest_denied", &about),
                said(lang, "y6_appeal_deny_reason", &about),
                verdicts(&items, lang),
            ];
            lines.join("\n")
        };
        message.push_str("\n\n");
        if self.judgement.decision == Decision::DeniedForGood {
            message.push_str(&said(lang, "y6_appeal_final", &[]));
        } else {
            let days = self.rules.cooldown_after(self.db, &self.appeal.id).await?;
            let about = [
                ("days", days.to_string()),
                ("url", page_of(sender.guild_id)),
            ];
            let about = about
                .each_ref()
                .map(|(name, value)| (*name, value.as_str()));
            message.push_str(&said(lang, "y6_appeal_retry", &about));
        }
        Ok(message)
    }
}
