//! `/dashboard/{guild_id}/staff-management`: the grades of the staff, its poles, its
//! clearance levels and the messages that list it.
use runique::prelude::serde_json::{Map, Value, json};

use crate::formulaires::shared::{
    page_form::{
        Sent::{Json, Number, NumberIfAny, Toggle, Words, WordsOrNull},
        page_form,
    },
    settings_parts::written,
};

page_form!(
    /// A grade, new or changed: `guild::staff::grade_changes`.
    GradeDetails,
    "staff_grade",
    &[
        ("name", Words),
        ("level", Number),
        ("discordRoleId", WordsOrNull),
        ("hierarchyId", WordsOrNull),
        ("clearanceLevelId", WordsOrNull),
        ("color", WordsOrNull),
        ("isResponsable", Toggle),
    ],
);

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
        let creates = written(&self.form, "poleRoleId") == CREATES_ROLE;
        body.insert("createPoleRole".into(), json!(creates));
        if creates {
            body.insert("poleRoleId".into(), Value::Null);
        }
        let made = body.remove("madeSeparatorId").unwrap_or_default();
        match written(&self.form, "separatorStyle") {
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
    /// `POST …/poles/{pole_id}/import`: a grade for who has a role, by the bot.
    ImportedGrade,
    "staff_import",
    &[("discordRoleId", Words), ("grade", Words)],
);

page_form!(
    /// A clearance level: `guild::staff::clearance_levels`, which gives its rank to a
    /// new one without any.
    LevelDetails,
    "staff_level",
    &[
        ("name", Words),
        ("color", WordsOrNull),
        ("rank", NumberIfAny),
    ],
);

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
    /// `POST …/places`: the roles and the channels of the staff
    /// (`guild::staff::settings::change`).
    StaffPlaces,
    "staff_places",
    &[
        ("baseStaffRoleId", WordsOrNull),
        ("testStaffRoleId", WordsOrNull),
        ("formerStaffRoleId", WordsOrNull),
        ("staffAnnouncementChannelId", WordsOrNull),
        ("meetingAnnouncementChannelId", WordsOrNull),
        ("meetingVoiceChannelId", WordsOrNull),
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
    /// (`guild::staff::organisation_chart::write`).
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
