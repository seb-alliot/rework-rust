//! The menu an action asks its members with.
use base_discord::requests::messages::{
    components::Component,
    menus::{Asked, Menu},
};
use guild_temp_voice::presentation::PanelMode;

use crate::{
    clicks::click::Click,
    panel::{PREFIX, menus, people::people_in},
};

/// Up to `most` members, anyone of the server; on a flat panel only those in voice but
/// `left_out`, under the same name. `None` when there is nobody to offer.
pub async fn members(
    click: &Click<'_>,
    action: &str,
    placeholder: String,
    most: u8,
    left_out: Option<&str>,
) -> Option<Component> {
    let asked = Asked {
        most,
        ..Asked::one(format!("{PREFIX}{action}"), placeholder)
    };
    if click.presentation.mode != PanelMode::Flat {
        return Some(Component::menu(Menu::of_members(asked)));
    }
    let mut present = people_in(&click.around.guild_id, &click.channel_id).await;
    present.retain(|person| Some(person.id.as_str()) != left_out);
    present.truncate(menus::MOST_CHOICES);
    let offered = u8::try_from(present.len()).unwrap_or(u8::MAX);
    let asked = Asked {
        most: Ord::min(most, offered),
        ..asked
    };
    (!present.is_empty()).then(|| menus::people(asked, &present))
}
