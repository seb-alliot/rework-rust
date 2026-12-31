//! The voice channel of the captcha: whether it can serve, and who it is open to.
// Bot: voiceCaptchaService.ts, `checkVoiceReadiness` and `checkUnverifiedRoleAccess`.
use runique::prelude::tracing;

use crate::captcha::{Captcha, chosen};
use base_bot::told::voice_intents::{VoiceAct, announced};
use base_discord::{
    DiscordError,
    members::nickname_and_voice::disconnect,
    requests::changes::Target,
    rights::permissions::{
        ADMINISTRATOR, CONNECT, MANAGE_ROLES, MOVE_MEMBERS, SPEAK, VIEW_CHANNEL,
    },
    server_content::{
        channel_rules::{self, RuleChange},
        server::{self, Channel, Role, Server, kind},
    },
};
use guild_moderation::bot_texts::said;

/// What the bot must have there, and how the staff is told of it.
const NEEDED: [(u128, &str); 5] = [
    (VIEW_CHANNEL, "x9_vcaptcha_perm_view"),
    (CONNECT, "x9_vcaptcha_perm_connect"),
    (SPEAK, "x9_vcaptcha_perm_speak"),
    // To take the members out once their code is said, and who comes out of turn.
    (MOVE_MEMBERS, "x9_vcaptcha_perm_move"),
    // To open the channel to one member, then to close it.
    (MANAGE_ROLES, "x9_vcaptcha_perm_manage_roles"),
];

/// The channel chosen, when the captcha can be said in it; else why not, for the staff or
/// the member to read.
pub async fn usable<'a>(captcha: &Captcha<'a>) -> Result<&'a str, String> {
    let (guild_id, lang) = (captcha.guild_id(), captcha.lang);
    let Some(channel_id) = chosen(captcha.settings.captcha_voice_channel_id.as_ref()) else {
        return Err(said(lang, "x9_vcaptcha_no_voice_channel", &[]));
    };
    let read = async {
        let server = server::server(guild_id).await?;
        let bot = server::member(guild_id, &server::bot_id().await?).await?;
        Ok::<_, DiscordError>((server, bot))
    };
    let unavailable = || said(lang, "x9_vcaptcha_bot_unavailable", &[]);
    let (server, bot) = read.await.map_err(|error| {
        tracing::warn!(%error, guild_id, "salon du captcha vocal non vérifié");
        unavailable()
    })?;
    let (Some(server), Some(bot)) = (server.as_ref(), bot.as_ref()) else {
        return Err(unavailable());
    };
    let is_voice = |channel: &&Channel| matches!(channel.kind, kind::VOICE | kind::STAGE);
    let Some(channel) = server.channel(channel_id).filter(is_voice) else {
        return Err(said(lang, "x9_vcaptcha_channel_not_found", &[]));
    };
    let missing = NEEDED
        .iter()
        .filter(|(needed, _)| !server.allows(channel_id, bot, *needed));
    let missing: Vec<String> = missing.map(|(_, key)| said(lang, key, &[])).collect();
    if !missing.is_empty() {
        let list = missing.join(", ");
        return Err(said(
            lang,
            "x9_vcaptcha_bot_perms_missing",
            &[("list", &list)],
        ));
    }
    check_role(captcha, server, channel)?;
    Ok(channel_id)
}

/// The newcomers must see the channel, and not be able to enter it by themselves: they
/// would all hear the codes of one another.
fn check_role(captcha: &Captcha<'_>, server: &Server, channel: &Channel) -> Result<(), String> {
    let lang = captcha.lang;
    let Some(role_id) = captcha.unverified_role_id() else {
        return Err(said(lang, "x9_vcaptcha_no_role", &[]));
    };
    let Some(role) = server.roles.iter().find(|role| role.id == role_id) else {
        return Err(said(lang, "x9_vcaptcha_role_not_found", &[]));
    };
    let values = [("role", role.name.as_str())];
    if !may(server, channel, role, VIEW_CHANNEL) {
        return Err(said(lang, "x9_vcaptcha_role_cannot_see", &values));
    }
    if may(server, channel, role, CONNECT) {
        return Err(said(lang, "x9_vcaptcha_role_can_join", &values));
    }
    Ok(())
}

/// Whether a member who only has this role has the permission `needed` in the channel.
fn may(server: &Server, channel: &Channel, role: &Role, needed: u128) -> bool {
    let everyone = server.roles.iter().find(|role| server.is_everyone(role));
    let mut granted = everyone.map_or(0, Role::permissions) | role.permissions();
    if granted & ADMINISTRATOR != 0 {
        return true;
    }
    for id in [server.id(), role.id.as_str()] {
        let (allow, deny) = channel.rule_of(id);
        granted = (granted & !deny) | allow;
    }
    granted & needed == needed
}

/// Opens the channel to one member.
pub async fn open_to(
    captcha: &Captcha<'_>,
    channel_id: &str,
    user_id: &str,
) -> Result<(), DiscordError> {
    let server = server::server(captcha.guild_id()).await?;
    let channel = server.as_ref().as_ref();
    let channel = channel.and_then(|server| server.channel(channel_id));
    let now = channel.map_or((0, 0), |channel| channel.rule_of(user_id));
    let opened = RuleChange {
        allow: CONNECT | VIEW_CHANNEL,
        ..RuleChange::default()
    };
    let why = said(captcha.lang, "x9_vcaptcha_reason_turn", &[]);
    channel_rules::change(channel_id, Target::Member(user_id), now, opened, &why).await
}

pub async fn close_to(captcha: &Captcha<'_>, channel_id: &str, user_id: &str, reason: &str) {
    let why = said(captcha.lang, reason, &[]);
    if let Err(error) = channel_rules::remove(channel_id, user_id, &why).await {
        let guild_id = captcha.guild_id();
        tracing::warn!(%error, guild_id, user_id, "salon du captcha vocal resté ouvert au membre");
    }
}

/// Takes the member out of voice. `label` is what the journal of the voice channels says
/// of who did it.
pub async fn put_out(captcha: &Captcha<'_>, user_id: &str, reason: &str, label: &str) {
    let guild_id = captcha.guild_id();
    let why = said(captcha.lang, reason, &[]);
    let act = disconnect(guild_id, user_id, &why);
    let done = announced(guild_id, user_id, VoiceAct::Disconnect, label, act).await;
    if let Err(error) = done {
        tracing::warn!(%error, guild_id, user_id, "membre non sorti du captcha vocal");
    }
}
