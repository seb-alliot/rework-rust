//! `/dashboard/{guild_id}/staff-management`: the poles of the staff, its chart and the
//! messages that list it.
use runique::prelude::serde_json::{Map, Value, json};

use form_shared::{
    page_form::{
        Sent::{Json, Toggle, Words, WordsOrNull},
        page_form,
    },
    settings_parts::field_text,
};

page_form!(
    /// A pole, new or changed, which the bot writes: `separators` gives the rest.
    PoleDetails,
    "staff_pole",
    &[
        ("isStaff", Toggle),
        ("name", Words),
        ("description", WordsOrNull),
        ("color", Words),
        ("icon", WordsOrNull),
        ("discordRoleId", WordsOrNull),
        ("responsableUserId", WordsOrNull),
        ("parentHierarchyId", WordsOrNull),
        ("poleRoleId", WordsOrNull),
        ("separatorStyle", WordsOrNull),
        ("separatorRoleId", WordsOrNull),
        ("madeSeparatorId", WordsOrNull),
    ],
);

/// The pole role that is made with the pole.
const CREATES_ROLE: &str = "__create__";
/// The separator that is a role of the server, not one of Kotbo's styles.
const OWN_ROLE: &str = "role";

impl PoleDetails {
    /// Its separator and its role, as the bot reads them.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        let creates = field_text(&self.form, "poleRoleId") == CREATES_ROLE;
        body.insert("createPoleRole".into(), json!(creates));
        if creates {
            body.insert("poleRoleId".into(), Value::Null);
        }
        let made = body.remove("madeSeparatorId").unwrap_or_default();
        match field_text(&self.form, "separatorStyle") {
            "" => {
                body.insert("separatorRoleId".into(), Value::Null);
            }
            OWN_ROLE => {
                body.insert("separatorStyle".into(), Value::Null);
            }
            // A style keeps the role made for it; without one the bot makes it.
            _ => {
                body.insert("separatorRoleId".into(), made);
            }
        }
    }
}

page_form!(
    /// A message that lists the staff, which the bot writes on Discord.
    ListPanel,
    "staff_panel",
    &[
        ("title", Words),
        ("channelId", Words),
        ("hierarchyId", WordsOrNull),
    ],
);

page_form!(
    /// A grade, a pole or a member dragged elsewhere in the chart or the list.
    StaffMove,
    "staff_move",
    &[
        ("before", WordsOrNull),
        ("pole", WordsOrNull),
        ("from", Words),
        ("grade", Words),
    ],
);

page_form!(
    /// `POST …/canvas`: the drawing, as its script holds it
    /// (`guild::staff::organisation_chart::save_chart`).
    ChartDrawing,
    "staff_drawing",
    &[("canvas", Json)],
);

page_form!(
    /// `POST …/canvas/poles`: a pole made from the drawing, by the bot.
    DrawnPole,
    "staff_drawn_pole",
    &[("name", Words), ("parentHierarchyId", WordsOrNull)],
);
