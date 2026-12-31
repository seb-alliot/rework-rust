//! Who writes in the chat of a channel, written on Discord.
pub mod category;
pub mod presence;
pub mod roles;

use runique::prelude::{HashSet, tracing};

use base_discord::{
    DiscordError, requests::changes::Target, rights::permissions::SEND_MESSAGES,
    server_content::server::Member,
};
use discord_shared::voices::voice;
use guild_temp_voice::{
    open::{self, TempChannel},
    rights::change_to,
    writing::{
        ModeRules, Origin, Place, WRITES_NO_MORE, WRITES_WHILE_PRESENT, WriteMode, change_of_mode,
        rules_of, silenced,
    },
};

use crate::{
    around::Around,
    channel::{
        OnDiscord,
        bot::let_bot_write,
        held::{held, may_everyone_write},
        roles_let_in,
    },
};

fn rules_for(
    mode: Option<WriteMode>,
    channel: &OnDiscord,
    open: &TempChannel,
    is_owner_present: bool,
) -> ModeRules {
    let place = Place {
        rules: &channel.rules,
        is_owner_present,
        everyone_in_category: channel.everyone_in_category(),
        owner_in_category: channel.in_category(&open.owner_id),
    };
    rules_of(mode, &place)
}

/// Makes `mode`, the one set on the channel, decide again of the writing of its owner and
/// of everyone, which a lock had changed.
pub async fn give_back_to(
    mode: WriteMode,
    channel: &mut OnDiscord,
    open: &TempChannel,
) -> Result<(), DiscordError> {
    let owner_is_in = voice::place_of(&open.guild_id, &open.owner_id);
    let is_owner_present = owner_is_in.as_deref() == Some(channel.id.as_str());
    let rules = rules_for(Some(mode), channel, open, is_owner_present);
    let (owner, everyone) = (&open.owner_id, &open.guild_id);
    // The owner first: refused in between, they would be silent at home.
    channel.write(Target::Member(owner), rules.owner).await?;
    channel.write(Target::Role(everyone), rules.everyone).await
}

/// What `mode` gives a member in voice who has no exception. Unknown on the server, they are
/// taken for someone who writes.
pub fn lets_write(
    around: &Around,
    channel: &OnDiscord,
    mode: Option<WriteMode>,
    member: Option<&Member>,
) -> bool {
    match mode {
        Some(WriteMode::Everyone | WriteMode::InVoice) => true,
        Some(WriteMode::OwnerOnly | WriteMode::Nobody) => false,
        None => member.is_none_or(|member| {
            let category = channel.category.as_ref();
            let rules = category.map(|category| category.rules.as_slice());
            let rules = rules.unwrap_or_default();
            held(around.server(), member, rules) & SEND_MESSAGES != 0
        }),
    }
}

/// Changes who writes, `None` for what the category says, and remembers it. `present` are
/// those in voice there. Within the turn of the channel, just read: who comes in meanwhile
/// waits, and is then seen in the new mode.
pub async fn change_mode(
    around: &Around,
    channel: &mut OnDiscord,
    next: Option<WriteMode>,
    present: &HashSet<String>,
) -> Result<(), DiscordError> {
    let Some(open) = open::read(&channel.id) else {
        return Ok(());
    };
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let former = WriteMode::in_fact(&open, &channel.rules, may_everyone_write);
    let transition = change_of_mode(&open, &channel.rules, present, former, next);

    let rules = rules_for(next, channel, &open, present.contains(&open.owner_id));
    // Among those who write for being there, the owner gets it below, and once only.
    if !transition.to_write.contains(&open.owner_id) {
        let owner = Target::Member(&open.owner_id);
        channel.write(owner, rules.owner).await?;
    }
    let everyone = Target::Role(&around.guild_id);
    channel.write(everyone, rules.everyone).await?;
    change_roles(around, channel, &open, next).await;
    // Most modes deny it to `@everyone`, the bot included.
    let_bot_write(around, channel).await;

    for member_id in &transition.to_write {
        let member = Target::Member(member_id);
        if channel.try_to_write(member, WRITES_WHILE_PRESENT).await {
            open::change(&channel.id, |open| {
                open.origins.mark(member_id, Origin::Presence);
            });
        }
    }
    for member_id in &transition.to_take_back {
        // The owner has what the new mode gives them: only the reason goes.
        if *member_id == open.owner_id {
            open::change(&channel.id, |open| open.origins.forget(member_id));
        } else {
            take_back(channel, member_id).await;
        }
    }
    // A rule by name wins over that of `@everyone`: the trusted would go on writing.
    for member_id in silenced(&open, &channel.rules, present, next) {
        take_back(channel, &member_id).await;
    }

    open::change(&channel.id, |open| open.write_mode = next);
    // It holds on Discord, which is what was asked for: only a restart would lose it.
    if let Err(error) = open::save_write_mode(around.db(), &channel.id, next).await {
        let channel_id = &channel.id;
        tracing::warn!(%error, channel_id, "mode d'écriture du salon vocal non enregistré");
    }
    Ok(())
}

/// Takes the writing back and forgets where it came from: remembered, coming back in voice
/// wouldn't give it again.
async fn take_back(channel: &mut OnDiscord, member_id: &str) {
    let member = Target::Member(member_id);
    if channel.try_to_write(member, WRITES_NO_MORE).await {
        open::change(&channel.id, |open| open.origins.forget(member_id));
    }
}

/// The roles let in by the generator, the one the channel is reserved for, then the others.
async fn change_roles(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
    next: Option<WriteMode>,
) {
    let mut apart = roles_let_in::roles_let_in(around, channel, open);
    for role_id in &apart {
        let change = WriteMode::for_role_let_in(next, channel.in_category(role_id));
        channel.try_to_write(Target::Role(role_id), change).await;
    }
    if let Some(reserved) = roles::reserved_role(around, &channel.id).await
        && !apart.contains(&reserved)
    {
        // It was given the writing with the channel: a mode that closes the chat takes it
        // back without denying it, its members may be in voice.
        if !matches!(next, None | Some(WriteMode::Everyone)) {
            let change = change_to(SEND_MESSAGES, None);
            channel.try_to_write(Target::Role(&reserved), change).await;
        }
        apart.push(reserved);
    }
    let following = roles::following(around, channel, &apart);
    roles::align(channel, &following, next.is_none()).await;
}
