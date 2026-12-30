//! What is kept and told of a channel that was just opened.
use runique::prelude::{Set, tracing};

use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{data_server::data_server, db::create_or_change};
use base_discord::server_content::server::kind;
use discord_shared::language::{said, said_with};
use entities_measures::guild_channel_record::{ActiveModel, Column};
use guild_temp_voice::{generators::Generator, open, writing::WriteMode};

use super::Newcomer;
use crate::{
    around::Around,
    channel::{OnDiscord, held::may_everyone_write},
    journal::{self, Entry, Line},
};

/// Its owner is still known once it is gone; and the automations may answer.
pub async fn opened(around: &Around, channel: &OnDiscord, owner: &Newcomer) {
    let (guild_id, channel_id) = (&around.guild_id, &channel.id);
    let category_id = category_id_of(channel);
    let listed = category_id.and_then(|id| around.server().channel(id));
    let row = ActiveModel {
        // In a network, the registry is the one of its main server.
        guild_id: Set(data_server(around.db(), guild_id).await),
        channel_id: Set(channel_id.clone()),
        name: Set(channel.name.clone()),
        kind: Set(i32::from(kind::VOICE)),
        parent_id: Set(category_id.map(str::to_string)),
        parent_name: Set(listed.map(|category| category.name.clone())),
        is_temp_voice: Set(true),
        owner_id: Set(Some(owner.id.clone())),
        owner_name: Set(Some(owner.name.clone())),
        deleted_at: Set(None),
        ..Default::default()
    };
    let key = [Column::GuildId, Column::ChannelId];
    if let Err(error) = create_or_change(around.db(), row, &key).await {
        tracing::warn!(%error, channel_id, "salon vocal non inscrit au registre des salons");
    }
    let created = BusinessEvent::TempVoiceCreated {
        channel_id: channel_id.clone(),
        user_id: owner.id.clone(),
    };
    announce(guild_id, &created);
}

fn category_id_of(channel: &OnDiscord) -> Option<&str> {
    channel
        .category
        .as_ref()
        .map(|category| category.id.as_str())
}

async fn note(around: &Around, channel: &OnDiscord, label: String, lines: Vec<Line>) {
    let entry = Entry {
        channel_id: &channel.id,
        category_id: category_id_of(channel),
        actor: None,
        label,
        lines,
        is_error: false,
    };
    journal::write(around, entry).await;
}

pub async fn own_settings_laid(around: &Around, channel: &OnDiscord, owner: &Newcomer) {
    let label = said_with(
        around.lang,
        "log_tempvoice_saved_applied_creation",
        &[("name", &owner.tag)],
    );
    let whose = said(around.lang, "log_tempvoice_field_owner");
    let lines = vec![(whose, format!("<@{}>", owner.id), true)];
    note(around, channel, label, lines).await;
}

pub async fn created(
    around: &Around,
    channel: &OnDiscord,
    owner: &Newcomer,
    generator: &Generator,
) {
    let lang = around.lang;
    let line = |which: &str, value: String| {
        let name = said(lang, &format!("log_tempvoice_field_{which}"));
        (name, value, true)
    };
    let member = format!("<@{}>", owner.id);
    let category = match &generator.category_id {
        Some(id) => format!("<#{id}>"),
        None => said(lang, "log_tempvoice_val_none"),
    };
    let mut lines = vec![
        line("trigger", member.clone()),
        line("owner", member),
        line("generator", format!("<#{}>", generator.channel_id)),
        line("category", category),
    ];
    if let Some(open) = open::read(&channel.id) {
        let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
        let mode = WriteMode::in_fact(&open, &channel.rules, may_everyone_write);
        lines.push(line("initial_mode", mode.label(lang)));
    }
    let label = said(lang, "log_tempvoice_created");
    note(around, channel, label, lines).await;
}
