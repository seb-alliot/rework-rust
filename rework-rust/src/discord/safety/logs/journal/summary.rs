//! What the dashboard keeps of an embed of the journals (`logDispatch.ts`, `embedSummary`).
use base_discord::requests::messages::Embed;
use guild_discord_logs::publishing::cut;

const LONGEST_DETAILS: usize = 900;
const FIELDS_KEPT: usize = 4;

/// The title, without the emoji it starts with.
pub(super) fn action(embed: &Embed) -> String {
    let title = embed.title.trim();
    let bare = title.trim_start_matches(|c: char| !c.is_alphanumeric());
    if bare.is_empty() { title } else { bare }.to_string()
}

pub(super) fn details(embed: &Embed) -> String {
    let fields = embed.fields.iter().take(FIELDS_KEPT);
    let fields = fields.map(|(name, value, _)| {
        // The value already names the member.
        if name.trim().to_lowercase().starts_with("membre") {
            value.clone()
        } else {
            format!("{name}: {value}")
        }
    });
    let fields = fields.collect::<Vec<_>>().join(" | ");
    let description = embed.description.as_deref().unwrap_or_default().trim();
    let parts = [description, fields.as_str()];
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        return "Aucun détail.".to_string();
    }
    cut(&parts.join(" | "), LONGEST_DETAILS)
}
