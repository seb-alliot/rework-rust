//! The button to reserve: what it offers depends on the roles of who clicks, and on what
//! the server decided.
use base_discord::{
    requests::messages::{
        components::Component,
        menus::{Asked, Choice, Menu},
    },
    server_content::server::Role,
};
use base_writing::sent_values::cut_text;
use guild_temp_voice::{acting::Action, reservation::Offer};

use super::{for_role, stop_without_role};
use crate::{
    actions::{Stop, allowed},
    clicks::click::Click,
    panel::{
        PREFIX,
        icons::{PROFILE, WARNING},
        menus::MOST_CHOICES,
    },
    sub_panels::{Screen, choosing, notice},
    texts::{panel, panel_with},
    writing::roles::reserved_role,
};

/// Discord takes no more in a choice.
const LONGEST_NAME: usize = 100;

pub async fn open(click: &mut Click<'_>) -> Result<(), Stop> {
    allowed(click, Action::Reserve)?;
    stop_without_role(click)?;
    match click.offer.clone() {
        // A single one: the button puts the reservation, then takes it off.
        Offer::Role(role_id) => for_role::apply(click, for_role::Wish::Toggle(role_id)).await,
        Offer::Members => ask_members(click).await,
        Offer::OneOf(role_ids) => ask_role(click, &role_ids).await,
        Offer::AnyRole | Offer::Nothing => ask_role(click, &[]).await,
    }
}

async fn ask_members(click: &Click<'_>) -> Result<(), Stop> {
    let placeholder = panel(click.around.lang, "reserve_members_placeholder");
    let most = MOST_CHOICES as u8;
    let menu = choosing::members(click, "reserve_membres", placeholder, most, None).await;
    let Some(menu) = menu else {
        return Err(Stop::Told(click.text(WARNING, "err_nobody_to_reserve_for")));
    };
    let hint = notice(click.text(PROFILE, "reserve_members_hint"));
    let screen = Screen::under(vec![hint], vec![menu]);
    Ok(click.answers.show(screen).await?)
}

/// Among `role_ids`, or any role of the server when none of them is left. The one it is
/// reserved for is ticked: taking the tick off opens the channel again.
async fn ask_role(click: &Click<'_>, role_ids: &[String]) -> Result<(), Stop> {
    let (around, lang) = (&click.around, click.around.lang);
    let reserved = reserved_role(around, &click.channel_id).await;
    let (hint, placeholder) = match &reserved {
        Some(role_id) => (
            panel_with(lang, "reserve_role_hint_set", &[("role", role_id)]),
            "reserve_role_untick",
        ),
        None => (panel(lang, "reserve_role_hint"), "reserve_role_pick"),
    };
    let asked = Asked {
        least: 0,
        ..Asked::one(format!("{PREFIX}reserve_select"), panel(lang, placeholder))
    };
    let offered = role_ids
        .iter()
        .filter_map(|id| role_of(click, id))
        .take(MOST_CHOICES);
    let choices: Vec<Choice> = offered
        .map(|role| Choice {
            label: cut_text(&role.name, LONGEST_NAME).to_string(),
            value: role.id.clone(),
            is_chosen: Some(&role.id) == reserved.as_ref(),
            ..Choice::default()
        })
        .collect();
    let menu = if choices.is_empty() {
        // Discord refuses a role that is gone.
        let chosen = reserved.as_ref().filter(|id| role_of(click, id).is_some());
        Menu::of_roles(asked, chosen.map(String::as_str))
    } else {
        Menu::of_choices(asked, choices)
    };
    let screen = Screen::under(vec![notice(hint)], vec![Component::menu(menu)]);
    Ok(click.answers.show(screen).await?)
}

fn role_of<'a>(click: &'a Click<'_>, id: &str) -> Option<&'a Role> {
    let mut roles = click.around.server().roles.iter();
    roles.find(|role| role.id == id)
}
