//! The new channel, made on Discord.
use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    server_content::{
        channel_changes::{ChannelSettings, create_or_why},
        server::kind,
    },
};
use discord_shared::language::said_with;
use guild_temp_voice::{
    generators::{Generator, channel_name},
    open::{self, TempChannel},
    rights::{ChannelRules, Rule, Visibility, rules_at_birth},
};

use super::{Newcomer, refused};
use crate::{
    around::Around,
    channel::{Category, OnDiscord},
    own_settings::admitted::Admitted,
};

/// The category of the generator, `Some(None)` without one or once it is gone; `None` when
/// nothing can be opened: the bot lacks a right there, which the member is told.
pub async fn category_of(
    around: &Around,
    owner: &Newcomer,
    generator: &Generator,
) -> Option<Option<Category>> {
    let read = match &generator.category_id {
        Some(category_id) => Category::read(category_id).await,
        None => Ok(None),
    };
    let missing = match &read {
        Ok(category) => refused::missing_of_bot(around, generator, category.as_ref()),
        // Hidden from the bot, which may do nothing there.
        Err(DiscordError::Refused(403)) => refused::all_needed(around, generator),
        Err(error) => {
            let (guild_id, generator_id) = (&around.guild_id, &generator.channel_id);
            tracing::error!(%error, guild_id, generator_id, "catégorie du générateur vocal illisible");
            return None;
        }
    };
    if missing.is_empty() {
        return read.ok();
    }
    refused::for_the_bots_rights(around, owner, generator, &missing).await;
    None
}

pub async fn make(
    around: &Around,
    owner: &Newcomer,
    generator: &Generator,
    category: Option<Category>,
    banned: &[Admitted],
) -> Option<OnDiscord> {
    let guild_id = around.guild_id.as_str();
    let inherited = category.as_ref().map(|category| category.rules.clone());
    // Discord would refuse the whole channel for someone who left the server: a rule keeps
    // them out right after.
    let banned = banned.iter().filter(|one| one.on_server().is_some());
    let banned: Vec<String> = banned.map(|one| one.id.clone()).collect();
    let policy = &generator.policy;
    let inherited = inherited.unwrap_or_default();
    let rules = rules_at_birth(guild_id, &owner.id, inherited, policy, &banned);
    let given: Vec<Rule> = rules.iter().map(Rule::from).collect();
    let settings = ChannelSettings {
        name: Some(channel_name(
            &generator.name_template,
            &owner.name,
            around.lang,
        )),
        kind: Some(kind::VOICE),
        parent_id: category.as_ref().map(|category| category.id.clone()),
        user_limit: Some(policy.seats),
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    let reason = said_with(
        around.lang,
        "panel_tempvoice_audit_create",
        &[("user", &owner.tag)],
    );
    match create_or_why(guild_id, &settings, &reason).await {
        Ok(made) => Some(OnDiscord {
            id: made.id,
            name: made.name,
            seats: policy.seats,
            rules: ChannelRules {
                guild_id: guild_id.to_string(),
                bot_id: around.bot_id.clone(),
                rules: given,
            },
            category,
            has_lost_category: false,
            reason: String::new(),
        }),
        Err(refusal) => {
            let why = refusal.in_full();
            tracing::error!(guild_id, why, "salon vocal temporaire non créé");
            None
        }
    }
}

pub async fn remember(
    around: &Around,
    channel_id: &str,
    owner: &Newcomer,
    generator: &Generator,
    seen_by: Visibility,
) {
    let mut open = TempChannel::new(&around.guild_id, &owner.id, generator);
    open.visibility = Some(seen_by);
    open::keep(channel_id, open.clone());
    if let Err(error) = open::add(around.db(), channel_id, &open).await {
        tracing::error!(%error, channel_id, "salon vocal temporaire non enregistré");
    }
}
