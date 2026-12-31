//! An invitation just made, and what becomes of it.
use runique::{prelude::*, translation::Lang};
use twilight_model::gateway::payload::incoming::InviteCreate;

use super::{APPROVE, REJECT};
use crate::settings::tell_of_invitation;
use base_database::db::now;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::invitations,
};
use base_writing::format::iso_date;
use discord_shared::screens::panels::{DANGER, PRIMARY};
use entities_protection::{
    invite_approval_request::ActiveModel as NewRequest, raid_protection_config::Model,
};
use guild_moderation::bot_texts::said;
use member_notifications::{
    kinds,
    sending::{Notice, Severity, Ways, send_or_log},
};

const YELLOW: u32 = 0xfee75c;
const SECONDS_IN_HOUR: u64 = 3600;

pub struct Created<'a> {
    pub db: &'a ADb,
    pub settings: &'a Model,
    pub creator_id: &'a str,
    pub invite: &'a InviteCreate,
    pub lang: Lang,
}

/// Discord writes 0 for any number.
fn uses_of(max_uses: u64) -> String {
    match max_uses {
        0 => "∞".to_string(),
        uses => uses.to_string(),
    }
}

impl Created<'_> {
    fn said(&self, what: &str, values: &[(&str, &str)]) -> String {
        said(self.lang, &format!("x7_inviteguard_{what}"), values)
    }

    async fn remove(&self, why: &str) {
        let code = self.invite.code.as_str();
        let reason = self.said(why, &[]);
        if let Err(error) = invitations::remove(code, &reason).await {
            tracing::warn!(%error, code, "invitation non supprimée");
        }
    }

    async fn tell_creator(&self, message: &str) {
        let notice = Notice {
            guild_id: &self.settings.guild_id,
            user_id: self.creator_id,
            kind: &kinds::INVITATION_UPDATED,
            title: &self.said("notify_title", &[]),
            message,
            severity: Severity::Info,
            link: None,
            actor_id: None,
            data: None,
        };
        send_or_log(self.db, notice, Ways::default()).await;
    }

    async fn tell_staff(&self, color: u32, title: &str, description: String) {
        let embed = Embed {
            title: self.said(title, &[]),
            color,
            description: Some(description),
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        tell_of_invitation(self.settings, &Message::embed(embed)).await;
    }

    pub async fn refuse_in_emergency(&self) {
        self.remove("emergency_active_reason").await;
        self.tell_creator(&self.said("emergency_notify", &[])).await;
        let description = self.said("emergency_description", &[("user", self.creator_id)]);
        self.tell_staff(DANGER, "emergency_title", description)
            .await;
    }

    pub async fn refuse_for_many(&self) {
        let code = self.invite.code.as_str();
        self.remove("unitary_reason").await;
        self.tell_creator(&self.said("unitary_notify", &[("code", code)]))
            .await;
        let uses = uses_of(self.invite.max_uses);
        let values = [("code", code), ("user", self.creator_id), ("uses", &uses)];
        let description = self.said("unitary_description", &values);
        self.tell_staff(YELLOW, "unitary_title", description).await;
    }

    pub async fn tell_of_too_many(&self, count: usize) {
        let guild_id = self.settings.guild_id.as_str();
        let creator_id = self.creator_id;
        tracing::warn!(guild_id, creator_id, count, "invitations créées en rafale");
        let count = count.to_string();
        let seconds = self.settings.invite_spam_window_sec.to_string();
        let values = [
            ("user", creator_id),
            ("count", &count),
            ("seconds", &seconds),
        ];
        let description = self.said("spam_description", &values);
        self.tell_staff(DANGER, "spam_title", description).await;
    }

    /// Removes the invitation: the bot makes it again once the staff agrees.
    pub async fn ask_the_staff(&self) -> Result<(), DbErr> {
        let invite = self.invite;
        self.remove("pending_reason").await;
        let request = NewRequest {
            guild_id: Set(self.settings.guild_id.clone()),
            creator_id: Set(self.creator_id.to_string()),
            channel_id: Set(invite.channel_id.to_string()),
            invite_code: Set(Some(invite.code.clone())),
            max_uses: Set(i32::try_from(invite.max_uses).unwrap_or(1)),
            max_age_sec: Set(i32::try_from(invite.max_age).unwrap_or(0)),
            temporary: Set(invite.temporary),
            ..Default::default()
        };
        let request = request.insert(self.db).await?;
        self.tell_creator(&self.said("pending_notify", &[])).await;

        let expires = match invite.max_age {
            0 => self.said("never", &[]),
            // To the nearest hour.
            seconds => format!("{}h", (seconds + SECONDS_IN_HOUR / 2) / SECONDS_IN_HOUR),
        };
        let uses = uses_of(invite.max_uses);
        let params = [("uses", uses.as_str()), ("expires", expires.as_str())];
        let creator = format!("<@{0}> (`{0}`)", self.creator_id);
        let channel = format!("<#{}>", invite.channel_id);
        let embed = Embed {
            title: self.said("pending_title", &[]),
            color: PRIMARY,
            fields: vec![
                (self.said("field_creator", &[]), creator, true),
                (self.said("field_channel", &[]), channel, true),
                (
                    self.said("field_params", &[]),
                    self.said("params_value", &params),
                    false,
                ),
            ],
            footer: Some(self.said("request_footer", &[("id", &request.id)])),
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let button = |style, prefix: &str, label: &str| {
            let custom_id = format!("{prefix}{}", request.id);
            Button::new(style, custom_id, self.said(label, &[]))
        };
        let buttons = Component::buttons(vec![
            button(Style::Success, APPROVE, "button_approve").with_emoji("✅"),
            button(Style::Danger, REJECT, "button_reject").with_emoji("❌"),
        ]);
        let message = Message::embed(embed).with_components(vec![buttons]);
        tell_of_invitation(self.settings, &message).await;
        Ok(())
    }
}
