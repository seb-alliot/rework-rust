//! How the message of arrival looks, which `components/welcome/appearance.html` edits.
use runique::{
    prelude::{serde_json, *},
    utils::aliases::ADb,
};

use entities_servers::welcome_config::Entity;

#[derive(Serialize)]
pub struct Look {
    /// `TEXT`, `EMBED` or `V2`.
    layout: String,
    /// `KOTBO`, `LIGHT`, `DARK` or `CUSTOM`, which has a color.
    background: String,
    color: Option<String>,
    pings_member: bool,
    deletes_on_leave: bool,
    /// One is drawn at random, the message itself among them.
    texts: Vec<String>,
    buttons: Vec<LookButton>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LookButton {
    emoji: Option<String>,
    label: String,
    url: String,
}

/// None without the settings of the server.
pub async fn load(db: &ADb, guild_id: &str) -> Result<Option<Look>, DbErr> {
    let saved = search!(Entity => GuildId eq guild_id).first(db).await?;
    Ok(saved.map(|saved| Look {
        layout: saved.welcome_layout,
        background: saved.welcome_card_background,
        color: saved.welcome_card_color,
        pings_member: saved.welcome_ping_member,
        deletes_on_leave: saved.welcome_delete_on_leave,
        texts: saved.welcome_extra_messages.unwrap_or_default(),
        buttons: serde_json::from_value(saved.welcome_buttons).unwrap_or_default(),
    }))
}
