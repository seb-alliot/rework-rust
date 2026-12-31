//! Choosing someone: among those in voice, or in the whole server.
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Menu},
};
use guild_temp_voice::presentation::PanelMode;

use super::{NEUTRAL, Screen, notice_to_staff};
use crate::{
    clicks::click::Click,
    panel::{PREFIX, menus, people::people_in},
    texts::{panel, panel_with},
};

pub async fn screen(click: &Click<'_>) -> Screen {
    let lang = click.around.lang;
    let present = people_in(&click.around.guild_id, &click.channel_id).await;
    // A flat panel is only about those present.
    let is_searched = click.presentation.mode != PanelMode::Flat;
    let suffix = |name: &str| {
        if is_searched {
            panel(lang, name)
        } else {
            String::new()
        }
    };
    let invitation = match present.len() {
        0 if is_searched => panel(lang, "who_empty_search"),
        0 => panel(lang, "who_empty_flat"),
        1..=menus::MOST_CHOICES => {
            let suffix = suffix("who_or_search_comma");
            panel_with(lang, "who_pick", &[("suffix", &suffix)])
        }
        _ => {
            let count = menus::MOST_CHOICES.to_string();
            let suffix = suffix("who_or_search_dash");
            let values = [("count", count.as_str()), ("suffix", suffix.as_str())];
            panel_with(lang, "who_truncated", &values)
        }
    };
    let mut embeds = notice_to_staff(click);
    embeds.push(Embed {
        title: panel(lang, "who_title"),
        description: Some(invitation),
        color: NEUTRAL,
        ..Embed::default()
    });

    let mut rows: Vec<Component> = menus::present(&present, lang).into_iter().collect();
    if is_searched {
        let placeholder = panel(lang, "search_placeholder");
        let asked = Asked::one(format!("{PREFIX}membre_select"), placeholder);
        rows.push(Component::menu(Menu::of_members(asked)));
    }
    Screen::door(embeds, rows)
}
