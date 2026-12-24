//! `POST /dashboard/{guild_id}/analytics/ghosts/{save,prune}`: who counts as a silent
//! member (`guild::members::ghost_members::configure`), and the cleanup, which the bot
//! does.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    ids_sent, numbers_sent, several_ids, toggle, toggles_sent, written,
};

const SWITCHES: [&str; 3] = ["enabled", "protectStaff", "protectBoosters"];
const NUMBERS: [&str; 4] = [
    "inactiveDays",
    "spectatorWindowDays",
    "gracePeriodDays",
    "maxPruneBatch",
];
const ROLES: &str = "protectedRoleIds";
const REASON: &str = "pruneReason";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SilentMembersSettings {
    pub form: Forms,
}

impl SilentMembersSettings {
    pub const NAME: &'static str = "silent_members";

    pub fn sent(&self) -> Value {
        let mut sent = numbers_sent(&self.form, &NUMBERS);
        sent.extend(toggles_sent(&self.form, &SWITCHES));
        sent.insert(ROLES.to_string(), json!(ids_sent(&self.form, ROLES)));
        sent.insert(REASON.to_string(), json!(written(&self.form, REASON)));
        Value::Object(sent)
    }
}

impl FormAccess for SilentMembersSettings {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in SWITCHES {
            toggle(form, name);
        }
        for name in NUMBERS {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, ROLES);
        form.field(&TextField::plaintext(REASON));
    }
}

impl RuniqueForm for SilentMembersSettings {}

const STATUSES: &str = "statuses";
const MEMBERS: &str = "userIds";
/// How many were seen in the preview, written by the member.
const COUNT: &str = "confirmCount";
const WHY: &str = "reason";

/// What `ghosts.js` fills in from the preview.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SilentMembersCleanup {
    pub form: Forms,
}

impl SilentMembersCleanup {
    pub const NAME: &'static str = "silent_cleanup";

    pub fn sent(&self) -> Value {
        let mut sent = numbers_sent(&self.form, &[COUNT]);
        for name in [STATUSES, MEMBERS] {
            sent.insert(name.to_string(), json!(ids_sent(&self.form, name)));
        }
        let why = Some(written(&self.form, WHY)).filter(|why| !why.is_empty());
        if let Some(why) = why {
            sent.insert(WHY.to_string(), json!(why));
        }
        Value::Object(sent)
    }
}

impl FormAccess for SilentMembersCleanup {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [STATUSES, MEMBERS] {
            several_ids(form, name);
        }
        for name in [COUNT, WHY] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for SilentMembersCleanup {}
