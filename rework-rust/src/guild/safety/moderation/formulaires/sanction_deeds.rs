//! What is written from the lists of the sanctions, of their reports and of their appeals:
//! `/dashboard/{guild_id}/security/sanctions`, and the case of a member.
//!
//! They are sent with the fields of the form `sc-actions` of the page, an `ActionForm`:
//! they bear its name.
use runique::prelude::serde_json::{self, Value};

use form_shared::{
    page_form::{
        Sent::{Lines, Several, Words},
        page_form,
    },
    settings_parts::{field_text, ids_sent},
};

page_form!(
    /// What a moderator writes of a sanction. `evidenceLinks`: one a line, as
    /// `report_form.js` sends them.
    WrittenReport,
    "action",
    &[
        ("incidentAt", Words),
        ("sanctionDurationLabel", Words),
        ("rules", Several),
        ("detailedReason", Words),
        ("evidenceLinks", Lines),
        ("additionalNotes", Words),
    ],
);

impl WrittenReport {
    pub fn written(&self, name: &str) -> String {
        field_text(&self.form, name).to_string()
    }

    /// The articles ticked.
    pub fn rules(&self) -> Vec<String> {
        ids_sent(&self.form, "rules")
    }

    pub fn notes(&self) -> Option<String> {
        Some(self.written("additionalNotes")).filter(|notes| !notes.is_empty())
    }

    pub fn links(&self) -> Vec<String> {
        let links = field_text(&self.form, "evidenceLinks").lines();
        let is_web = |link: &&str| {
            let link = link.to_lowercase();
            link.starts_with("http://") || link.starts_with("https://")
        };
        let links = links.map(str::trim).filter(is_web);
        links.map(str::to_string).collect()
    }
}

page_form!(
    /// What is answered to an appeal, or to a sanction that waits for an administrator.
    AppealReply,
    "action",
    &[("decision", Words), ("reason", Words)],
);

impl AppealReply {
    pub fn decision(&self) -> &str {
        field_text(&self.form, "decision")
    }

    /// What the member wrote for the one who asks, if anything.
    pub fn reason(&self) -> Option<&str> {
        Some(field_text(&self.form, "reason")).filter(|reason| !reason.is_empty())
    }
}

page_form!(
    /// The sanctions of a file, which the page read.
    ImportedSanctions,
    "action",
    &[("rows", Words), ("source", Words)],
);

impl ImportedSanctions {
    /// `null` for what isn't JSON: the import refuses it.
    pub fn rows(&self) -> Value {
        serde_json::from_str(field_text(&self.form, "rows")).unwrap_or_default()
    }

    pub fn source(&self) -> &str {
        field_text(&self.form, "source")
    }
}
