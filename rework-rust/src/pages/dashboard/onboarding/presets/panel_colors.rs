//! The colour of the panels the bot publishes: tickets, rules, quests, drops.
use runique::prelude::Serialize;

use tools::writing::translated_texts::text;

/// The first is the one of who picks none. Discord and Kotbo carry their own name.
const COLORS: [(&str, Name); 8] = [
    ("#5865F2", Name::Own("Discord")),
    ("#00E5FF", Name::Own("Kotbo")),
    ("#10B981", Name::Text("obp_col_emerald")),
    ("#F59E0B", Name::Text("obp_col_amber")),
    ("#EF4444", Name::Text("obp_col_red")),
    ("#EC4899", Name::Text("obp_col_pink")),
    ("#8B5CF6", Name::Text("obp_col_violet")),
    ("#64748B", Name::Text("obp_col_slate")),
];

pub const USUAL_COLOR: &str = COLORS[0].0;

enum Name {
    Own(&'static str),
    Text(&'static str),
}

#[derive(Serialize)]
pub struct PanelColor {
    value: &'static str,
    label: String,
}

pub fn panel_colors() -> Vec<PanelColor> {
    COLORS
        .iter()
        .map(|(value, name)| PanelColor {
            value,
            label: match name {
                Name::Own(name) => (*name).to_owned(),
                Name::Text(name) => text(name),
            },
        })
        .collect()
}
