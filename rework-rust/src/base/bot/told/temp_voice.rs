//! The temporary voice channels, where the TypeScript bot still draws: the state of a
//! channel as a picture.
use runique::prelude::{Duration, Serialize, serde_json::json};

/// The panel waits for it, and shows the state as text past that.
const LONGEST_DRAWING: Duration = Duration::from_secs(10);

/// One of the values of the state.
#[derive(Serialize)]
pub struct ShownValue {
    pub label: String,
    pub value: String,
    /// The name of an icon of the bot, `ktb_lock`.
    pub icon: &'static str,
}

/// The values as a PNG, in the `layout` and the `colours` the server chose.
pub async fn panel_picture(
    values: &[ShownValue],
    layout: &str,
    colours: &str,
) -> Result<Vec<u8>, String> {
    let asked = json!({ "values": values, "layout": layout, "colours": colours });
    let path = "temp-voice/panel-image";
    let drawn = super::send_to_bot_and_wait(path, &asked, LONGEST_DRAWING).await?;
    let drawn = drawn.bytes().await.map_err(|error| error.to_string())?;
    Ok(drawn.to_vec())
}
