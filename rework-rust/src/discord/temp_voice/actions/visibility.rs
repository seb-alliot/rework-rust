//! Choosing who sees the channel.
use runique::prelude::tracing;

use guild_temp_voice::{acting::Action, open, rights::Visibility};

use super::{Begun, Stop, begin};
use crate::{
    channel::visibility::apply,
    clicks::{click::Click, doors},
    panel::icons::of_visibility,
    sub_panels::Tab,
    texts::panel_with,
};

pub async fn choose(click: &mut Click<'_>, chosen: &str) -> Result<(), Stop> {
    let visibility = Visibility::named(chosen).unwrap_or_default();
    let changed = write(click, visibility).await;
    click.refresh_after(&changed);
    changed?;
    let lang = click.around.lang;
    let text = panel_with(
        lang,
        "visibility_changed",
        &[("value", &visibility.label(lang))],
    );
    let text = click.icons.before(of_visibility(visibility), &text);
    doors::redraw(click, Tab::Channel).await;
    click.answers.tell(text).await;
    Ok(())
}

async fn write(click: &mut Click<'_>, visibility: Visibility) -> Result<(), Stop> {
    let Begun {
        mut channel,
        turn: _turn,
    } = begin(click, Action::Lock).await?;
    let around = &click.around;
    // Remembered once Discord took it.
    click.open.visibility = Some(visibility);
    let acting_id = Some(click.call.user_id.as_str());
    apply(around, &mut channel, &click.open, acting_id).await?;
    let channel_id = &click.channel_id;
    open::change(channel_id, |open| open.visibility = Some(visibility));
    // It holds on Discord: only a restart would lose it.
    if let Err(error) = open::save_panel_state(around.db(), channel_id).await {
        tracing::warn!(%error, channel_id, "visibilité du salon vocal non enregistrée");
    }
    Ok(())
}
