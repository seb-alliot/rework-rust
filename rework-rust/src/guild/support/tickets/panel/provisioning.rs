//! The channels of the module: those of its settings are kept, the missing ones made. By
//! identifier, never by name: a channel renamed would be made twice.
// Bot: ticketProvisioning.ts; channelProvisioningService.ts.
use runique::{
    aliases::ADb,
    prelude::{Serialize, *},
    translation::Lang,
};

use crate::{
    cycle::{NotDone, said},
    setup::settings::TicketSettings,
};
use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    requests::changes::Target,
    rights::permissions::{MANAGE_CHANNELS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels,
        server::{bot_id, kind},
    },
};
use entities_servers::guild::{ActiveModel, Column, Entity};

/// What became of one of the channels.
#[derive(Clone, Serialize)]
pub struct Item {
    pub key: &'static str,
    pub id: String,
    pub name: String,
    /// Made now, or already there.
    pub created: bool,
}

/// What was done, whole or not: what was made before a failure is kept.
#[derive(Default)]
pub struct Provisioned {
    pub items: Vec<Item>,
    pub failure: Option<NotDone>,
}

impl Provisioned {
    /// The channel the panel goes in.
    pub fn panel_channel_id(&self) -> Option<&str> {
        let panel = self.items.iter().find(|item| item.key == "panelChannel");
        panel.map(|item| item.id.as_str())
    }
}

/// Makes the channels the server lacks, and writes the texts it left empty in its
/// language, `lang`. The panel is open to everyone, or to `only_seen_by` on a server
/// closed until a member is verified.
pub async fn provision(
    db: &ADb,
    guild_id: &str,
    lang: &Lang,
    reason: &str,
    only_seen_by: Option<&str>,
) -> Provisioned {
    let mut done = Provisioned::default();
    let mut changes = <ActiveModel as Default>::default();
    let made = Making {
        db,
        guild_id,
        lang,
        reason,
    };
    let made = made.all(only_seen_by, &mut done.items, &mut changes).await;
    changes.updated_at = Set(now());
    // Saved after a failure too: the next try takes up what is already there.
    let saved = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(guild_id))
        .exec(db)
        .await;
    done.failure = made.err().or(saved.err().map(NotDone::from));
    done
}

struct Making<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    lang: &'a Lang,
    reason: &'a str,
}

impl Making<'_> {
    async fn all(
        &self,
        only_seen_by: Option<&str>,
        items: &mut Vec<Item>,
        changes: &mut ActiveModel,
    ) -> Result<(), NotDone> {
        let Some(settings) = TicketSettings::of_server(self.db, self.guild_id).await? else {
            return Err(NotDone::Failed("serveur sans réglages".to_string()));
        };
        self.write_texts(&settings, changes);

        let everyone = Target::Role(self.guild_id);
        let bot_id = bot_id().await?;
        // Closed to everyone means closed to the bot too, without a rule of its own.
        let of_bot = || {
            let allowed = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY | MANAGE_CHANNELS;
            NewRule::new(Target::Member(&bot_id), allowed, 0)
        };
        // Closed to the staff as well: each ticket opens to those it is for.
        let category = ChannelSettings {
            name: Some(said(self.lang, "setup_channel_tickets_category")),
            kind: Some(kind::CATEGORY),
            rules: Some(vec![NewRule::new(everyone, 0, VIEW_CHANNEL), of_bot()]),
            ..ChannelSettings::default()
        };
        let known = settings.ticket_category_id.as_deref();
        let category = self.kept_or_made("category", known, category).await?;
        let category_id = category.id.clone();
        if category.created {
            changes.ticket_category_id = Set(Some(category_id.clone()));
        }
        items.push(category);

        let reads = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
        let mut rules = match only_seen_by {
            Some(role_id) => vec![
                NewRule::new(everyone, 0, VIEW_CHANNEL),
                NewRule::new(Target::Role(role_id), reads, SEND_MESSAGES),
            ],
            None => vec![NewRule::new(everyone, reads, SEND_MESSAGES)],
        };
        rules.push(of_bot());
        let panel = ChannelSettings {
            name: Some(said(self.lang, "setup_channel_tickets_panel")),
            kind: Some(kind::TEXT),
            parent_id: Some(category_id.clone()),
            rules: Some(rules),
            ..ChannelSettings::default()
        };
        let known = settings.ticket_channel_id.as_deref();
        let panel = self.kept_or_made("panelChannel", known, panel).await?;
        if panel.created {
            changes.ticket_channel_id = Set(Some(panel.id.clone()));
        }
        items.push(panel);

        let logs = ChannelSettings {
            name: Some(said(self.lang, "setup_channel_tickets_logs")),
            kind: Some(kind::TEXT),
            parent_id: Some(category_id),
            ..ChannelSettings::default()
        };
        let known = settings.ticket_log_channel_id.as_deref();
        let logs = self.kept_or_made("logChannel", known, logs).await?;
        if logs.created {
            changes.ticket_log_channel_id = Set(Some(logs.id.clone()));
        }
        items.push(logs);
        Ok(())
    }

    /// Those the staff wrote are never touched.
    fn write_texts(&self, settings: &TicketSettings, changes: &mut ActiveModel) {
        let usual = |written: &str, key: &str| match written.trim() {
            "" => Set(said(self.lang, &format!("ticket_default_{key}"))),
            _ => NotSet,
        };
        changes.ticket_embed_title = usual(&settings.ticket_embed_title, "panel_title");
        changes.ticket_embed_desc = usual(&settings.ticket_embed_desc, "panel_desc");
        let button = &settings.ticket_embed_button_text;
        changes.ticket_embed_button_text = usual(button, "panel_button");
        changes.ticket_welcome_title = usual(&settings.ticket_welcome_title, "welcome_title");
        changes.ticket_welcome_desc = usual(&settings.ticket_welcome_desc, "welcome_desc");
        changes.ticket_welcome_footer = usual(&settings.ticket_welcome_footer, "welcome_footer");
        let inactivity = &settings.ticket_inactivity_message;
        changes.ticket_inactivity_message = usual(inactivity, "inactivity");
    }

    /// The channel of the settings when it still does, any that takes messages for a
    /// text one; `wanted` made otherwise.
    async fn kept_or_made(
        &self,
        key: &'static str,
        known: Option<&str>,
        wanted: ChannelSettings,
    ) -> Result<Item, NotDone> {
        let found = match known.filter(|id| !id.is_empty()) {
            Some(id) => channels::read(id).await?,
            None => None,
        };
        let is_category = wanted.kind == Some(kind::CATEGORY);
        let kept = found.filter(|found| {
            let does = if is_category {
                found.kind == kind::CATEGORY
            } else {
                found.takes_messages() && !found.is_thread()
            };
            does && found.guild_id.as_deref() == Some(self.guild_id)
        });
        let created = kept.is_none();
        let channel = match kept {
            Some(kept) => kept,
            None => channel_changes::create_or_why(self.guild_id, &wanted, self.reason).await?,
        };
        Ok(Item {
            key,
            id: channel.id,
            name: channel.name,
            created,
        })
    }
}
