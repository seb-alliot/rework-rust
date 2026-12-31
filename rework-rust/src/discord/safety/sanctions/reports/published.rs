//! The message of an incident in the channel of the staff, and its thread, where each
//! report comes with what was said around it.
// Bot: reportService.ts, `publishIncident`.
use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::messages::{
        Mentions, Message,
        components::{Button, Component, Style},
        edit, post,
    },
    server_content::{
        channels,
        server::{self, User},
        threads::{self, NewThread},
    },
};
use base_web::response::Failure;
use discord_shared::screens::panels::DANGER;
use entities_protection::{
    member_report as report, raid_protection_config::Model as Settings, report_incident as incident,
};
use guild_moderation::bot_texts::said;
use guild_raid_protection::incidents::{Look, described, shortened};

use super::context;

const YELLOW: u32 = 0xfe_e7_5c;
const LONGEST_NAME: usize = 100;
const WEEK_MINUTES: u32 = 10_080;

pub struct Publication<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    /// Where the staff reads the reports.
    pub channel_id: &'a str,
    pub settings: &'a Settings,
    pub incident: &'a incident::Model,
    /// The report just added to it.
    pub report: &'a report::Model,
    pub lang: Lang,
}

impl Publication<'_> {
    /// Posts the incident the first time, writes over its message afterwards; the thread
    /// then gets the report.
    pub async fn publish(&self) -> Result<(), Failure> {
        let thread_id = match self.incident.message_id.as_deref() {
            Some(message_id) => self.write_over(message_id).await?,
            None => self.post_first().await?,
        };
        let Some(thread_id) = thread_id else {
            return Ok(());
        };
        let is_anonymous = self.settings.reports_anonymous;
        let header = context::header(self.report, is_anonymous, self.lang);
        post_quietly(&thread_id, &Message::text(header)).await;
        let said_around = context::said_around(self.db, self.guild_id, self.report, self.lang);
        if let Some(said_around) = said_around.await {
            post_quietly(&thread_id, &Message::text(said_around)).await;
        }
        Ok(())
    }

    /// Gives the thread it opens.
    async fn post_first(&self) -> Result<Option<String>, Failure> {
        let Some(channel) = channels::to_write_in(self.guild_id, self.channel_id).await? else {
            return Ok(None);
        };
        let ping = self.ping().unwrap_or_default();
        let message = Message {
            content: ping.content,
            mentions: ping.mentions,
            ..self.message().await?
        };
        let message_id = post(&channel.id, &message).await?;
        let target_id = self.incident.target_id.as_str();
        let account = server::ask_user(target_id).await.ok().flatten();
        let thread_id = if self.settings.reports_threads {
            let opened = self.open_thread(&channel.id, &message_id, account.as_ref());
            opened.await
        } else {
            None
        };
        incident::ActiveModel {
            id: Set(self.incident.id.clone()),
            channel_id: Set(Some(channel.id)),
            message_id: Set(Some(message_id)),
            thread_id: Set(thread_id.clone()),
            ..Default::default()
        }
        .update(self.db)
        .await?;
        if let Some(thread_id) = &thread_id {
            let (guild_id, lang) = (self.guild_id, self.lang);
            let card = context::card(self.db, guild_id, target_id, account.as_ref(), lang);
            post_quietly(thread_id, &Message::embed(card.await?)).await;
        }
        Ok(thread_id)
    }

    async fn open_thread(
        &self,
        channel_id: &str,
        message_id: &str,
        target: Option<&User>,
    ) -> Option<String> {
        let target_id = self.incident.target_id.as_str();
        let name = target.map_or(target_id, |target| target.username.as_str());
        let name = said(self.lang, "rpi_thread_name", &[("user", name)]);
        let thread = NewThread {
            name: &shortened(&name, LONGEST_NAME),
            minutes_before_archive: Some(WEEK_MINUTES),
            ..NewThread::default()
        };
        let opened = threads::open_on(channel_id, message_id, &thread, "").await;
        opened
            .inspect_err(|error| tracing::warn!(%error, message_id, "fil d'incident non ouvert"))
            .ok()
    }

    /// Gives its thread, unless it is gone. In a network, the incident may have been posted
    /// on another server than the one of the report.
    async fn write_over(&self, message_id: &str) -> Result<Option<String>, Failure> {
        let channel_id = self.incident.channel_id.as_deref().unwrap_or_default();
        if let Err(error) = edit(channel_id, message_id, &self.message().await?).await {
            tracing::warn!(%error, message_id, "message d'un incident non mis à jour");
        }
        let thread = match self.incident.thread_id.as_deref() {
            Some(thread_id) => channels::read(thread_id).await?,
            None => None,
        };
        let thread_id = thread.map(|thread| thread.id);
        if let Some(ping) = self.ping() {
            post_quietly(thread_id.as_deref().unwrap_or(channel_id), &ping).await;
        }
        Ok(thread_id)
    }

    /// The incident, with its buttons: written over without them, it would lose them.
    async fn message(&self) -> Result<Message, DbErr> {
        let look = Look {
            guild_id: self.guild_id,
            is_anonymous: self.settings.reports_anonymous,
            color: if self.incident.urgent { DANGER } else { YELLOW },
            lang: self.lang,
        };
        let embed = described(self.db, self.incident, &look).await?;
        let id = &self.incident.id;
        let button = |style: Style, action: &str, label: &str| {
            let label = said(self.lang, label, &[]);
            Button::new(style, format!("rprot:incident_{action}:{id}"), label)
        };
        let buttons = vec![
            button(Style::Success, "accept", "rpi_btn_accept"),
            button(Style::Secondary, "refuse", "rpi_btn_refuse"),
        ];
        Ok(Message::embed(embed).with_components(vec![Component::buttons(buttons)]))
    }

    /// What calls the moderators to an urgent report, when the server chose their role.
    fn ping(&self) -> Option<Message> {
        let role_id = self.settings.reports_mod_role_id.as_deref();
        let role_id = role_id.filter(|id| self.report.urgent && !id.is_empty())?;
        let urgent = said(self.lang, "rpi_urgent_ping", &[]);
        let ping = Message::text(format!("<@&{role_id}> {urgent}"));
        Some(ping.notifying(Mentions::of_role(role_id)))
    }
}

async fn post_quietly(channel_id: &str, message: &Message) {
    if let Err(error) = post(channel_id, message).await {
        tracing::warn!(%error, channel_id, "suite d'un signalement non postée");
    }
}
