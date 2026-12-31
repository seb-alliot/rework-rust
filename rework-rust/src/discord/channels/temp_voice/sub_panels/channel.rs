//! The channel itself: each button says the state, and changes it.
use base_discord::{DiscordError, requests::messages::components::Component};
use base_writing::sent_values::cut_text;
use guild_temp_voice::{
    acting::{Action, Role},
    presentation::Components,
    reservation::Offer,
};

use super::{Screen, if_allowed, notice, notice_to_staff};
use crate::{
    channel::OnDiscord,
    clicks::click::Click,
    panel::{buttons, icons::WARNING, menus, posting, state::State},
    texts::{panel, panel_with},
};

/// Discord takes no more in a button.
const LONGEST_LABEL: usize = 80;

pub async fn screen(click: &Click<'_>) -> Result<Screen, DiscordError> {
    let around = &click.around;
    let (lang, icons) = (around.lang, &click.icons);
    let channel = OnDiscord::read_alone(&around.guild_id, &click.channel_id).await?;
    let open = click.open_now();
    let state = State::read(around, &channel, &open).await;

    let may_lock = click.may(Action::Lock);
    let may_change_mode = click.may(Action::ChangeWriteMode).is_ok();
    let reserve = buttons::reserve(reserve_label(click, &state), icons);
    let row = vec![
        if_allowed(buttons::lock(&state, icons, lang), &may_lock),
        if_allowed(
            buttons::limit(&state, icons, lang),
            &click.may(Action::Limit),
        ),
        if_allowed(buttons::rename(&state, lang), &click.may(Action::Rename)),
        if_allowed(buttons::status(lang), &click.may(Action::ChangeStatus)),
        if_allowed(reserve, &click.may(Action::Reserve)),
    ];
    let mut rows = vec![
        Component::buttons(row),
        menus::write_mode(&state, may_change_mode, icons, lang),
        menus::visibility(&state, may_lock.is_ok(), icons, lang),
    ];
    if click.role == Role::Admin {
        rows.push(menus::staff_rights(&click.settings.staff_rights, lang));
    }

    let mut embeds = notice_to_staff(click);
    let wants_embeds = click.presentation.components == Components::Embed;
    if wants_embeds && posting::stays_containers(&click.channel_id) {
        let why = panel(lang, "v2_already");
        embeds.push(notice(icons.before(WARNING, &why)));
    }
    Ok(Screen::door(embeds, rows))
}

/// Names the role when there is only one to choose: who clicks is known here.
fn reserve_label(click: &Click<'_>, state: &State) -> String {
    let lang = click.around.lang;
    let Offer::Role(role_id) = &click.offer else {
        return buttons::reserve_label(state, lang);
    };
    let mut roles = click.around.server().roles.iter();
    let role = roles.find(|role| role.id == *role_id);
    let role = role.map_or_else(|| panel(lang, "this_role"), |role| role.name.clone());
    let name = if state.reserved_for.as_ref() == Some(role_id) {
        "btn_release_role"
    } else {
        "btn_reserve_role"
    };
    let label = panel_with(lang, name, &[("role", &role)]);
    cut_text(&label, LONGEST_LABEL).to_string()
}
