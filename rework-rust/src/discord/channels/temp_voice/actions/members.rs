//! What is done to a member: taken out, banned, let in, or no longer.
use runique::prelude::tracing;

use base_bot::told::voice_intents::{VoiceAct, announced};
use base_discord::{
    members::nickname_and_voice::{NOT_IN_VOICE, disconnect_or_why},
    requests::changes::Target as RuleTarget,
    rights::permissions::SEND_MESSAGES,
    server_content::{
        channel_rules::RuleChange,
        server::{self, Member},
    },
};
use discord_shared::{checks::failures::Failed, language::said_with, voices::voice};
use guild_temp_voice::{
    acting::{Action, MemberAction, may_act_on},
    open,
    rights::{BANNED, change_to, opens_everything},
    writing::{WriteMode, no_longer_trusted},
};

use super::{Stop, allowed, enter};
use crate::{
    channel::{
        OnDiscord,
        held::may_everyone_write,
        trusting::{let_in, offered_to_member},
    },
    clicks::{click::Click, doors},
    panel::icons::{BAN, CHECK, CROSS, KICK, WARNING},
    sub_panels::{Screen, choosing, member_card, notice},
    texts::{panel, panel_with},
};

#[derive(Clone, Copy)]
pub enum Gesture {
    Kick,
    Ban,
    Trust,
    Untrust,
}

impl Gesture {
    const fn action(self) -> MemberAction {
        match self {
            Self::Kick => MemberAction::Kick,
            Self::Ban => MemberAction::Ban,
            Self::Trust | Self::Untrust => MemberAction::Trust,
        }
    }

    /// As the former buttons and their menus are named.
    const fn name(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Ban => "ban",
            Self::Trust | Self::Untrust => "trust",
        }
    }
}

/// How the journal names who took someone out from the panel.
const FROM_PANEL: &str = "author_panel";

/// Where the member was chosen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChosenFrom {
    /// Their card, which is drawn again.
    Card,
    /// The menu of a former panel.
    Menu,
}

/// The former buttons: asks whom it is about.
pub async fn pick(click: &Click<'_>, gesture: Gesture) -> Result<(), Stop> {
    allowed(click, Action::To(gesture.action()))?;
    let (lang, name) = (click.around.lang, gesture.name());
    let placeholder = panel(lang, "pick_member_placeholder");
    let menu = choosing::members(click, &format!("{name}_select"), placeholder, 1, None).await;
    let Some(menu) = menu else {
        return Err(Stop::Told(click.text(WARNING, "err_nobody_to_act_on")));
    };
    let asked = notice(panel(lang, &format!("pick_{name}")));
    let screen = Screen::under(vec![asked], vec![menu]);
    Ok(click.answers.show(screen).await?)
}

/// The member as they are now, their roles above all.
pub async fn read(click: &Click<'_>, member_id: &str) -> Result<Member, Stop> {
    let member = server::ask_member(&click.around.guild_id, member_id).await?;
    member.ok_or_else(|| Stop::Told(panel(click.around.lang, "err_member_not_found")))
}

pub async fn act(
    click: &mut Click<'_>,
    member_id: &str,
    gesture: Gesture,
    from: ChosenFrom,
) -> Result<(), Stop> {
    let lang = click.around.lang;
    if member_id.is_empty() && from == ChosenFrom::Menu {
        return Err(Stop::Told(panel(lang, "err_no_member_selected")));
    }
    let member = read(click, member_id).await?;
    // Banned, the bot could no longer remove the channel once empty.
    if member.user.bot {
        return Err(Stop::Told(panel(lang, "err_bot_target")));
    }
    let done = apply(click, &member, gesture, from).await;
    click.refresh_after(&done);
    click.answers.tell(done?).await;
    if from == ChosenFrom::Card {
        doors::redraw_card(click, &member).await;
    }
    Ok(())
}

/// Gives what is told of it.
async fn apply(
    click: &mut Click<'_>,
    member: &Member,
    gesture: Gesture,
    from: ChosenFrom,
) -> Result<String, Stop> {
    let turn = enter(click).await?;
    let lang = click.around.lang;
    // Protected from their own guests, not from the staff.
    if from == ChosenFrom::Menu && member.id() == click.open.owner_id && !click.is_staff {
        return Err(Stop::Told(panel(lang, "err_owner_target")));
    }
    let mut channel = OnDiscord::read(&click.around.guild_id, &click.channel_id).await?;
    let target = member_card::target(click, &channel, member);
    let rights = &click.settings.staff_rights;
    let may = may_act_on(click.role, gesture.action(), rights, &target, lang);
    may.map_err(|refusal| Stop::Told(click.icons.before(WARNING, &refusal.said)))?;

    let (icon, name) = match gesture {
        Gesture::Trust => trust(click, &mut channel, member).await?,
        Gesture::Untrust => {
            untrust(click, &mut channel, member.id(), target.is_in_channel).await?;
            (CROSS, "access_revoked")
        }
        Gesture::Kick => {
            drop(turn);
            let reason = match from {
                ChosenFrom::Card => "audit_kick_panel",
                ChosenFrom::Menu => "audit_kick_owner",
            };
            if !take_out(click, member.id(), reason, FROM_PANEL).await? {
                let name = [("name", member.shown_name())];
                let gone = panel_with(lang, "err_target_not_in_voice", &name);
                return Ok(gone);
            }
            (KICK, "kicked")
        }
        Gesture::Ban => {
            let banned = RuleTarget::Member(member.id());
            channel.write(banned, BANNED).await?;
            open::change(&channel.id, |open| open.origins.forget(member.id()));
            drop(turn);
            let reason = match from {
                ChosenFrom::Card => "audit_ban_panel",
                ChosenFrom::Menu => "audit_ban_owner",
            };
            take_out_if_there(click, member.id(), reason, FROM_PANEL).await;
            (BAN, "banned")
        }
    };
    let text = panel_with(lang, name, &[("name", member.shown_name())]);
    // The bot has no icon of its own for adding someone: the former panels had this one.
    Ok(if from == ChosenFrom::Menu && name == "allowed_to_join" {
        format!("➕ {text}")
    } else {
        click.icons.before(icon, &text)
    })
}

async fn trust(
    click: &Click<'_>,
    channel: &mut OnDiscord,
    member: &Member,
) -> Result<(&'static str, &'static str), Stop> {
    let lang = click.around.lang;
    if channel.has_lost_category {
        return Err(Stop::Told(panel(lang, "err_category_missing")));
    }
    let Some(offered) = offered_to_member(&click.around, channel, member) else {
        let name = [("name", member.shown_name())];
        let why = panel_with(lang, "err_category_denies", &name);
        return Err(Stop::Told(why));
    };
    let_in(channel, &click.open, member.id(), offered).await?;
    // Part of an access isn't one, and is said so.
    Ok(if opens_everything(offered) {
        (CHECK, "allowed_to_join")
    } else {
        (WARNING, "partial_access")
    })
}

/// Takes back all they were given by name. Their exception on writing isn't an access: it
/// stays, and so does what being in voice gives them.
async fn untrust(
    click: &Click<'_>,
    channel: &mut OnDiscord,
    member_id: &str,
    is_present: bool,
) -> Result<(), Stop> {
    // The card is older than the ban, which removing their rule would lift.
    if channel.is_banned(member_id) {
        return Ok(());
    }
    let (around, open) = (&click.around, &click.open);
    let member = RuleTarget::Member(member_id);
    if let Some(writes) = open.write_exceptions.get(member_id) {
        let writing = change_to(SEND_MESSAGES, Some(*writes));
        let only_writing = RuleChange {
            unset: !SEND_MESSAGES,
            ..writing
        };
        channel.write(member, only_writing).await?;
        open::change(&channel.id, |open| open.origins.forget(member_id));
        return Ok(());
    }
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let mode = WriteMode::in_fact(open, &channel.rules, may_everyone_write);
    if let Some(change) = no_longer_trusted(mode, is_present) {
        channel.write(member, change).await?;
        open::change(&channel.id, |open| {
            open.origins.lower_to_presence(member_id);
        });
    } else {
        let reason = panel(around.lang, "audit_untrust");
        channel.remove_rule(member_id, &reason).await?;
        open::change(&channel.id, |open| open.origins.forget(member_id));
    }
    Ok(())
}

/// Takes them out of the voice channel; `false` for who wasn't in any. The journal of the
/// server is told who asked for it, as `author` says it.
async fn take_out(
    click: &mut Click<'_>,
    member_id: &str,
    reason: &str,
    author: &str,
) -> Result<bool, Failed> {
    let around = &click.around;
    let (lang, guild_id) = (around.lang, around.guild_id.as_str());
    let reason = panel(lang, reason);
    let tag = click.call.user_tag();
    let author = said_with(lang, &format!("log_tempvoice_{author}"), &[("tag", &tag)]);
    let act = disconnect_or_why(guild_id, member_id, &reason);
    match announced(guild_id, member_id, VoiceAct::Disconnect, &author, act).await {
        Ok(()) => {
            click.outcome.taken_out.push(member_id.to_string());
            Ok(true)
        }
        Err(refusal) if refusal.code == Some(NOT_IN_VOICE) => Ok(false),
        Err(refusal) => Err(refusal.into()),
    }
}

/// After a ban, which holds whatever becomes of this.
pub async fn take_out_if_there(click: &mut Click<'_>, member_id: &str, reason: &str, author: &str) {
    let place = voice::place_of(&click.around.guild_id, member_id);
    if place.as_deref() != Some(click.channel_id.as_str()) {
        return;
    }
    if let Err(failure) = take_out(click, member_id, reason, author).await {
        let channel_id = &click.channel_id;
        tracing::warn!(%failure, channel_id, member_id, "membre banni non sorti du salon vocal");
    }
}
