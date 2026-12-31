//! Giving the channel, or taking over one whose owner left: never both.
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
};
use discord_shared::voices::voice;
use guild_temp_voice::{
    acting::{Action, MemberAction, Role},
    generators::policy_of,
    ownership::ClaimedBy,
};

use super::{NEUTRAL, Screen, if_allowed, notice, notice_to_staff};
use crate::{
    around::now_in_ms,
    clicks::click::Click,
    journal::lifetime::in_words,
    ownership::seconds_before_claim,
    panel::{
        buttons::button,
        icons::{CLAIM, CROWN},
        menus,
    },
    texts::{panel, panel_with},
};

pub fn screen(click: &Click<'_>) -> Screen {
    if is_owner_present(click) {
        of_present_owner(click)
    } else {
        without_owner(click)
    }
}

/// As long as nothing says who is where, nobody is said to have left.
pub fn is_owner_present(click: &Click<'_>) -> bool {
    let guild_id = &click.around.guild_id;
    let place = voice::place_of(guild_id, &click.open.owner_id);
    !voice::is_known(guild_id) || place.as_deref() == Some(click.channel_id.as_str())
}

fn of_present_owner(click: &Click<'_>) -> Screen {
    let lang = click.around.lang;
    // Open to all for the day there is something to claim.
    if click.role == Role::Moderator && !click.is_staff {
        let nothing = notice(panel(lang, "claim_owner_here"));
        return Screen::door(vec![nothing], Vec::new());
    }
    let give = button(Style::Primary, "transfer", panel(lang, "btn_transfer"))
        .with_emoji(&click.icons.draw(CROWN));
    let may_give = click.may(Action::To(MemberAction::Transfer));
    let mut rows = vec![Component::buttons(vec![if_allowed(give, &may_give)])];
    if click.is_owner() && keeps_own_settings(click) {
        rows.push(menus::own_settings(lang));
    }
    Screen::door(notice_to_staff(click), rows)
}

/// Whether the server lets its members keep settings of their own.
pub fn keeps_own_settings(click: &Click<'_>) -> bool {
    let policy = policy_of(&click.around.generators, click.open.generator_id.as_deref());
    policy.is_none_or(|policy| policy.keeps_own_settings)
}

fn without_owner(click: &Click<'_>) -> Screen {
    let lang = click.around.lang;
    let since = click.open.owner_left_at.map(|left_at| {
        let duration = in_words(now_in_ms() - left_at, lang);
        panel_with(lang, "since_ago", &[("duration", &duration)])
    });
    let values = [
        ("owner", click.open.owner_id.as_str()),
        ("since", since.as_deref().unwrap_or_default()),
    ];
    let mut description = panel_with(lang, "no_owner_desc", &values);
    let why_not = why_not_claimed(click);
    if let Some(why) = &why_not {
        description.push_str("\n\n");
        description.push_str(why);
    }
    let embed = Embed {
        title: click.icons.before(CROWN, &panel(lang, "no_owner_title")),
        description: Some(description),
        color: NEUTRAL,
        ..Embed::default()
    };
    let label = format!("{CLAIM} {}", panel(lang, "btn_claim"));
    let claim = button(Style::Success, "claim", label).disabled(why_not.is_some());
    Screen::door(vec![embed], vec![Component::buttons(vec![claim])])
}

/// Said before the click; `None` for who may take the channel over.
pub fn why_not_claimed(click: &Click<'_>) -> Option<String> {
    if let Err(refusal) = click.may(Action::Claim) {
        return Some(refusal.said);
    }
    if click.is_staff {
        return None;
    }
    let lang = click.around.lang;
    if click.settings.ownership.claimed_by == ClaimedBy::Staff {
        return Some(panel(lang, "claim_moderators_only"));
    }
    let seconds = seconds_before_claim(&click.channel_id)?.to_string();
    let wait = [("seconds", seconds.as_str())];
    Some(panel_with(lang, "claim_wait_handover", &wait))
}
