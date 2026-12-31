//! Someone enters a generator: a channel of their own is made, set, and they are moved to
//! it.
mod made;
mod noted;
mod refused;

use runique::prelude::{AEngine, tracing};
use twilight_model::guild::Member;

use base_bot::told::voice_intents::{VoiceAct, announced};
use base_discord::members::nickname_and_voice::move_to;
use discord_shared::{checks::failures::Failed, language::said, voices::voice};
use guild_core::provisioning::UnderWay;
use guild_temp_voice::{
    acting::MemberAction,
    generators::Generator,
    open,
    own_settings::{self as saved_settings, OwnSettings},
    rights::Visibility,
    writing::WriteMode,
};

use super::{closing, of_discord};
use crate::{
    around::Around,
    channel::{OnDiscord, bot::let_bot_write, staff::keep_staff_in, visibility},
    own_settings::{self, admitted::admitted},
    ownership::is_there,
    panel::{posting, refresh},
    turns, writing,
};

/// Who enters a generator, as Discord just described them.
struct Newcomer {
    id: String,
    /// The name of their account.
    tag: String,
    /// The name they show on the server.
    name: String,
    role_ids: Vec<String>,
}

impl Newcomer {
    fn of(member: &Member) -> Self {
        let user = &member.user;
        let tag = match user.discriminator {
            0 => user.name.clone(),
            _ => format!("{}#{}", user.name, user.discriminator()),
        };
        let mut chosen = [&member.nick, &user.global_name].into_iter().flatten();
        let name = chosen.find(|name| !name.is_empty());
        Self {
            id: user.id.to_string(),
            tag,
            name: name.unwrap_or(&user.name).clone(),
            role_ids: member.roles.iter().map(ToString::to_string).collect(),
        }
    }
}

pub async fn enter(
    engine: &AEngine,
    guild_id: &str,
    member: &Member,
    generator: &Generator,
) -> Result<(), Failed> {
    let newcomer = Newcomer::of(member);
    // Coming and going quickly would open as many channels.
    let opening = UnderWay::start(&format!("temp-voice:{guild_id}:{}", newcomer.id));
    // Heard late, they may be in their channel already.
    if opening.is_none() || !is_there(guild_id, &generator.channel_id, &newcomer.id) {
        return Ok(());
    }
    let around = Around::read(engine, guild_id).await.map_err(of_discord)?;
    let Some(around) = around else {
        return Ok(());
    };
    let has_role = |id: &String| id == guild_id || newcomer.role_ids.contains(id);
    if generator
        .required_role_id
        .as_ref()
        .is_some_and(|id| !has_role(id))
    {
        refused::for_their_roles(&around, &newcomer).await;
        return Ok(());
    }
    open_for(&around, &newcomer, generator).await;
    Ok(())
}

async fn open_for(around: &Around, owner: &Newcomer, generator: &Generator) {
    let Some(category) = made::category_of(around, owner, generator).await else {
        return;
    };
    let own = if generator.policy.keeps_own_settings {
        saved_settings::read(around.db(), &around.guild_id, &owner.id).await
    } else {
        None
    };
    // Those they keep out never see the channel, not even for a moment.
    let banned = match &own {
        Some(own) => admitted(around, &owner.id, &own.banned, MemberAction::Ban).await,
        None => Vec::new(),
    };
    let made = made::make(around, owner, generator, category, &banned).await;
    let Some(mut channel) = made else {
        return;
    };

    let turn = turns::wait_for_channel(&channel.id).await;
    // Known from now on: whoever leaves at once, or a bot that stops, leaves no channel
    // behind that nothing would remove.
    let seen_by = own.as_ref().map(|own| own.visibility);
    let seen_by = seen_by.unwrap_or(generator.policy.visibility);
    made::remember(around, &channel.id, owner, generator, seen_by).await;

    if let Some(own) = &own {
        own_settings::lay(around, &mut channel, own, Some(banned)).await;
    } else if seen_by != Visibility::All {
        show(around, &mut channel).await;
    }
    if !move_there(around, owner, &channel.id).await {
        return;
    }
    noted::opened(around, &channel, owner).await;
    set_writing(around, &mut channel, owner, generator, own.as_ref()).await;
    if own.is_some() {
        if let Err(error) = open::save_panel_state(around.db(), &channel.id).await {
            let channel_id = &channel.id;
            tracing::warn!(%error, channel_id, "état du salon vocal non enregistré");
        }
        noted::own_settings_laid(around, &channel, owner).await;
    }
    // A category that closes the chat to `@everyone` closes it to the bot too.
    let_bot_write(around, &mut channel).await;
    if generator.policy.is_locked {
        keep_staff_in(around, &mut channel, &owner.id, None).await;
    }
    // Drawing takes time: the others don't wait for it.
    drop(turn);
    let posted = posting::post(around, &channel);
    refresh::after_posting(&around.engine, &around.guild_id, &channel.id, posted).await;
    let (channel_id, name) = (&channel.id, &channel.name);
    tracing::info!(
        guild_id = around.guild_id,
        channel_id,
        name,
        "salon vocal créé"
    );
    noted::created(around, &channel, owner, generator).await;
}

async fn show(around: &Around, channel: &mut OnDiscord) {
    let Some(open) = open::read(&channel.id) else {
        return;
    };
    if let Err(error) = visibility::apply(around, channel, &open, None).await {
        let channel_id = &channel.id;
        tracing::warn!(%error, channel_id, "visibilité du générateur non appliquée");
    }
}

/// Fails for someone who left meanwhile: their channel goes with them.
async fn move_there(around: &Around, owner: &Newcomer, channel_id: &str) -> bool {
    const NO_REASON: &str = "";

    let (guild_id, owner_id) = (&around.guild_id, &owner.id);
    let author = said(around.lang, "log_tempvoice_author_system");
    let act = move_to(guild_id, owner_id, channel_id, NO_REASON);
    let moved = announced(guild_id, owner_id, VoiceAct::Move, &author, act).await;
    let Err(error) = moved else {
        return true;
    };
    tracing::warn!(%error, channel_id, owner_id, "membre non déplacé, salon vocal annulé");
    let why = said(around.lang, "panel_tempvoice_audit_move_failed");
    // Refused, the channel stays known: the next start removes it.
    if closing::is_removed(channel_id, &why).await {
        closing::forget(&around.engine, channel_id).await;
    }
    false
}

/// The mode the owner saved, else being in voice when the generator asks for it: the rules
/// of the others were given at the birth.
async fn set_writing(
    around: &Around,
    channel: &mut OnDiscord,
    owner: &Newcomer,
    generator: &Generator,
    own: Option<&OwnSettings>,
) {
    let initial = generator.policy.text_chat.write_mode();
    let initial = initial.filter(|mode| *mode == WriteMode::InVoice);
    let mode = own.and_then(|own| own.write_mode).or(initial);
    if mode.is_none() {
        return;
    }
    let mut present = voice::present_in(&around.guild_id, &channel.id);
    // Discord may not have said yet that they changed channel.
    if is_there(&around.guild_id, &generator.channel_id, &owner.id) {
        present.insert(owner.id.clone());
    }
    if let Err(error) = writing::change_mode(around, channel, mode, &present).await {
        let channel_id = &channel.id;
        tracing::warn!(%error, channel_id, "mode d'écriture initial non appliqué");
    }
}
