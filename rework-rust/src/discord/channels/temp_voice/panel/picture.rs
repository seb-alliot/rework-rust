//! The state as a picture, for the layouts Discord doesn't have. The TypeScript bot draws
//! it.
use base_bot::told::temp_voice::panel_picture;
use base_discord::requests::{attached_files::AttachedFile, messages::Embed};
use guild_temp_voice::presentation::Presentation;

use super::{card, icons::Icons, state::State};
use crate::{around::Around, texts::panel};

/// A picture shows no mention: the role is named.
fn reserved_role_name(around: &Around, state: &State) -> Option<String> {
    let role_id = state.reserved_for.as_ref()?;
    let mut roles = around.server().roles.iter();
    let role = roles.find(|role| role.id == *role_id);
    Some(role.map_or_else(
        || panel(around.lang, "role_unknown"),
        |role| role.name.clone(),
    ))
}

/// The embed and the file it shows. The error says why the picture wasn't drawn.
pub async fn drawn(
    around: &Around,
    channel_id: &str,
    state: &State,
    presentation: &Presentation,
    icons: &Icons,
) -> Result<(Embed, AttachedFile), String> {
    let values = card::values(state, reserved_role_name(around, state), around.lang);
    let (layout, colours) = (presentation.layout.name(), presentation.colours.name());
    let content = panel_picture(&values, layout, colours).await?;
    let name = presentation.picture_name(channel_id);
    let embed = Embed {
        image: Some(format!("attachment://{name}")),
        ..card::outline(state, icons, around.lang)
    };
    Ok((
        embed,
        AttachedFile {
            name,
            content: content.into(),
        },
    ))
}
