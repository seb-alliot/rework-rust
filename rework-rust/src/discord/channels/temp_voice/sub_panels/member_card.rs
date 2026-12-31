//! The card of a member: what may be done to them, and why the rest may not.
use base_discord::{
    DiscordError,
    requests::messages::{
        Embed,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::server::{Member, Role as ServerRole, Server},
};
use discord_shared::voices::voice;
use guild_temp_voice::{
    acting::{MemberAction, Refusal, Target, may_act_on},
    own_settings::not_asked_about,
};

use super::{NEUTRAL, Screen, if_allowed};
use crate::{
    channel::OnDiscord,
    clicks::click::Click,
    panel::{
        PREFIX,
        buttons::button,
        icons::{BAN, CHECK, CROSS, CROWN, DOT, KICK, MESSAGE, VOICE, WARNING},
    },
    texts::panel,
};

/// The name of a field without one.
const NO_NAME: &str = "\u{200b}";

/// `channel` as it was just read: it says who is let in.
pub fn target(click: &Click<'_>, channel: &OnDiscord, member: &Member) -> Target {
    let place = voice::place_of(&click.around.guild_id, member.id());
    Target {
        name: Some(member.shown_name().to_string()),
        is_staff: click.around.is_protected(member),
        is_owner: member.id() == click.open.owner_id,
        is_oneself: member.id() == click.call.user_id,
        is_in_channel: place.as_deref() == Some(channel.id.as_str()),
        is_trusted: channel.is_trusted(member.id()),
    }
}

pub async fn screen(click: &Click<'_>, member: &Member) -> Result<Screen, DiscordError> {
    let guild_id = &click.around.guild_id;
    let channel = OnDiscord::read_alone(guild_id, &click.channel_id).await?;
    let target = target(click, &channel, member);
    let (lang, rights) = (click.around.lang, &click.settings.staff_rights);
    let may = |action| may_act_on(click.role, action, rights, &target, lang);
    let may_kick = may(MemberAction::Kick);
    let may_ban = may(MemberAction::Ban);
    let may_trust = may(MemberAction::Trust);
    let may_give = may(MemberAction::Transfer);

    let mut embed = described(click, member, &target, channel.is_banned(member.id()));
    // The first reason explains the greyed buttons, not one for each.
    let refusals = [&may_kick, &may_ban, &may_trust, &may_give];
    if let Some(refusal) = refusals.into_iter().find_map(|may| may.as_ref().err()) {
        let why = click.icons.before(WARNING, &refusal.said);
        embed.fields.push((NO_NAME.to_string(), why, false));
    }

    let act = |style, name: &str, action: MemberAction, icon, allowed: &Result<(), Refusal>| {
        let id = format!("{name}:{}", member.id());
        let button = button(style, &id, action.label(&target, lang));
        if_allowed(button.with_emoji(&click.icons.draw(icon)), allowed)
    };
    let (trust, trust_icon) = if target.is_trusted {
        ("m_untrust", CROSS)
    } else {
        ("m_trust", CHECK)
    };
    let actions = vec![
        act(Style::Danger, "m_kick", MemberAction::Kick, KICK, &may_kick),
        act(Style::Danger, "m_ban", MemberAction::Ban, BAN, &may_ban),
        act(
            Style::Success,
            trust,
            MemberAction::Trust,
            trust_icon,
            &may_trust,
        ),
    ];
    let mut ownership = vec![act(
        Style::Primary,
        "m_transfer",
        MemberAction::Transfer,
        CROWN,
        &may_give,
    )];
    ownership.extend(ask_again(click, member, &target).await);

    let mut rows = vec![Component::buttons(actions), Component::buttons(ownership)];
    if !target.is_owner && !member.user.bot {
        rows.push(write_exception(click, member, may_trust.is_ok()));
    }
    Ok(Screen::under(vec![embed], rows))
}

fn described(click: &Click<'_>, member: &Member, target: &Target, is_banned: bool) -> Embed {
    let lang = click.around.lang;
    let (access_icon, access) = if is_banned {
        (BAN, "access_banned")
    } else if target.is_trusted {
        (CHECK, "access_allowed")
    } else {
        (DOT, "access_not_allowed")
    };
    let (presence_icon, presence) = if target.is_in_channel {
        (VOICE, "presence_in")
    } else {
        (DOT, "presence_out")
    };
    let shown = |icon, name| click.icons.before(icon, &panel(lang, name));
    let role = highest_role(click.around.server(), member);
    let role = role.map_or_else(|| panel(lang, "role_member"), |role| role.name.clone());
    Embed {
        title: member.shown_name().to_string(),
        color: NEUTRAL,
        fields: vec![
            (
                panel(lang, "field_presence"),
                shown(presence_icon, presence),
                true,
            ),
            (
                panel(lang, "field_access"),
                shown(access_icon, access),
                true,
            ),
            (panel(lang, "field_role"), role, true),
        ],
        ..Embed::default()
    }
}

/// `None` for who only has the one of everybody. Of two at the same height, the older one.
pub fn highest_role<'a>(server: &'a Server, member: &Member) -> Option<&'a ServerRole> {
    let roles = server.roles_of(member);
    let own = roles.filter(|role| !server.is_everyone(role));
    own.min_by_key(|role| (-role.position, role.id.len(), role.id.as_str()))
}

/// For the owner who said not to be asked about them again.
async fn ask_again(click: &Click<'_>, member: &Member, target: &Target) -> Option<Button> {
    if !click.is_owner() || target.is_owner {
        return None;
    }
    let (around, owner_id) = (&click.around, &click.open.owner_id);
    let silenced = not_asked_about(around.db(), &around.guild_id, owner_id).await;
    silenced.iter().any(|id| id == member.id()).then(|| {
        let id = format!("m_redemander:{}", member.id());
        let label = panel(around.lang, "chat_ask_reset");
        button(Style::Secondary, &id, label).with_emoji(&click.icons.draw(MESSAGE))
    })
}

/// Whether they write whatever the mode. The owner has none: theirs follows the mode.
fn write_exception(click: &Click<'_>, member: &Member, is_active: bool) -> Component {
    let lang = click.around.lang;
    let open = click.open_now();
    let chosen = match open.write_exceptions.get(member.id()) {
        None => "follow",
        Some(true) => "allow",
        Some(false) => "deny",
    };
    let choices = ["follow", "allow", "deny"].map(|choice| Choice {
        label: panel(lang, &format!("chat_exception_{choice}")),
        value: choice.to_string(),
        is_chosen: choice == chosen,
        ..Choice::default()
    });
    let id = format!("{PREFIX}m_ecrire:{}", member.id());
    let asked = Asked {
        disabled: !is_active,
        ..Asked::one(id, panel(lang, "chat_exception_placeholder"))
    };
    Component::menu(Menu::of_choices(asked, choices.into()))
}
