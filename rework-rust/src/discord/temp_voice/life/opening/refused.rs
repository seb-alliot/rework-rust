//! No channel is opened: the bot lacks a right, or the member a role. They are told.
use runique::prelude::tracing;

use base_bot::told::voice_intents::{VoiceAct, announced};
use base_discord::{
    members::nickname_and_voice::disconnect,
    requests::messages::{Message, tell},
    rights::permissions::{
        CONNECT, DEAFEN_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES, MANAGE_ROLES, MOVE_MEMBERS,
        MUTE_MEMBERS, READ_MESSAGE_HISTORY, SEND_MESSAGES, SPEAK, VIEW_CHANNEL,
    },
};
use discord_shared::language::{said, said_with};
use guild_temp_voice::{generators::Generator, rights::needed_of_bot};

use super::Newcomer;
use crate::{
    around::Around,
    channel::{Category, held::held},
    journal::{self, Entry},
};

fn name_of(around: &Around, permission: u128) -> String {
    let name = match permission {
        MANAGE_CHANNELS => "managechannels",
        MOVE_MEMBERS => "movemembers",
        MUTE_MEMBERS => "mutemembers",
        DEAFEN_MEMBERS => "deafenmembers",
        MANAGE_MESSAGES => "managemessages",
        SEND_MESSAGES => "sendmessages",
        READ_MESSAGE_HISTORY => "readmessagehistory",
        MANAGE_ROLES => "manageroles",
        VIEW_CHANNEL => "viewchannel",
        CONNECT => "connect",
        SPEAK => "speak",
        other => return other.to_string(),
    };
    said(around.lang, &format!("panel_tempvoice_perm_{name}"))
}

/// The rights the bot lacks in the category, or on the server without one, by name.
pub fn missing_of_bot(
    around: &Around,
    generator: &Generator,
    category: Option<&Category>,
) -> Vec<String> {
    let rules = category.map_or(&[][..], |category| category.rules.as_slice());
    let held = held(around.server(), around.bot(), rules);
    let needed = needed_of_bot(&generator.policy).into_iter();
    let missing = needed.filter(|permission| held & permission == 0);
    missing.map(|one| name_of(around, one)).collect()
}

pub fn all_needed(around: &Around, generator: &Generator) -> Vec<String> {
    let needed = needed_of_bot(&generator.policy).into_iter();
    needed.map(|one| name_of(around, one)).collect()
}

pub async fn for_the_bots_rights(
    around: &Around,
    member: &Newcomer,
    generator: &Generator,
    missing: &[String],
) {
    let lang = around.lang;
    let names = missing.join(&said(lang, "panel_tempvoice_perm_sep"));
    let guild_id = &around.guild_id;
    tracing::warn!(
        guild_id,
        missing = names,
        "droits manquants pour les vocaux temporaires"
    );
    let trigger = said(lang, "log_tempvoice_field_trigger");
    let entry = Entry {
        channel_id: &generator.channel_id,
        category_id: generator.category_id.as_deref(),
        actor: None,
        label: said(lang, "log_tempvoice_create_refused"),
        lines: vec![
            (trigger, format!("<@{}>", member.id), true),
            (
                said(lang, "log_tempvoice_field_missing_perms"),
                names.clone(),
                false,
            ),
        ],
        is_error: true,
    };
    journal::write(around, entry).await;
    let sentence = if missing.len() > 1 {
        "panel_tempvoice_dm_missing_perms_many"
    } else {
        "panel_tempvoice_dm_missing_perms_one"
    };
    let server = around.server().name.as_str();
    let text = said_with(lang, sentence, &[("guild", server), ("perms", &names)]);
    write_to(around, member, text).await;
}

/// The generator asks for a role they don't have: they are taken out of it.
pub async fn for_their_roles(around: &Around, member: &Newcomer) {
    let (guild_id, lang) = (&around.guild_id, around.lang);
    let reason = said(lang, "panel_tempvoice_audit_generator_restricted");
    let author = said(lang, "log_tempvoice_author_missing_role");
    let member_id = &member.id;
    let act = disconnect(guild_id, member_id, &reason);
    let done = announced(guild_id, member_id, VoiceAct::Disconnect, &author, act).await;
    if let Err(error) = done {
        tracing::warn!(%error, guild_id, member_id, "membre sans le rôle requis non sorti du générateur");
    }
    let server = around.server().name.as_str();
    let text = said_with(
        lang,
        "panel_tempvoice_dm_missing_role",
        &[("guild", server)],
    );
    write_to(around, member, text).await;
}

/// In private. Who closed their messages chose so: nothing fails.
async fn write_to(around: &Around, member: &Newcomer, text: String) {
    let server = around.server().name.as_str();
    let sent_from = said_with(around.lang, "y3_patch_sent_from", &[("server", server)]);
    if let Err(refusal) = tell(&member.id, Message::text(text), &sent_from).await {
        let (member_id, why) = (&member.id, refusal.in_full());
        tracing::debug!(member_id, why, "message du générateur vocal non reçu");
    }
}
