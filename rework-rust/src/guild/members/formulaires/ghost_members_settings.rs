//! Who counts as a silent member, and who is never kicked:
//! `POST /dashboard/{guild_id}/analytics/ghosts/save` and
//! `PATCH /api/dashboard/guilds/{guild_id}/ghost-members/config`, both written by
//! `guild::members::ghost_members::configure`.
use runique::prelude::{serde_json::Value, *};

use base::common::{
    database::db::set_if_present,
    web::sent_values::{cut_text, text},
};
use entities_measures::ghost_analyzer_config::{self, ActiveModel};
use form_shared::{
    page_form::{
        Field, PageForm,
        Sent::{NumberIfAny, Several, Toggle, Words},
        describe,
    },
    sent_columns::make_whole,
};

const MOST_PROTECTED_ROLES: usize = 50;
const LONGEST_REASON: usize = 400;

#[form(
    schema = ghost_analyzer_config,
    fields = [
        enabled, inactive_days, spectator_window_days, grace_period_days, protect_staff,
        protect_boosters, max_prune_batch, prune_reason
    ]
)]
pub struct GhostMembersSettings;

impl PageForm for GhostMembersSettings {
    const NAME: &'static str = "silent_members";
    const FIELDS: &'static [Field] = &[
        ("enabled", Toggle),
        ("inactiveDays", NumberIfAny),
        ("spectatorWindowDays", NumberIfAny),
        ("gracePeriodDays", NumberIfAny),
        ("protectStaff", Toggle),
        ("protectBoosters", Toggle),
        ("protectedRoleIds", Several),
        ("maxPruneBatch", NumberIfAny),
        ("pruneReason", Words),
    ];
}

impl RuniqueForm for GhostMembersSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// A role's identifier, as the bot accepts one here.
fn is_role_id(id: &str) -> bool {
    (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

impl GhostMembersSettings {
    /// `2.5` days are 2. After `request.form`.
    pub fn with_whole_numbers(&mut self) {
        let numbers = [
            "inactive_days",
            "spectator_window_days",
            "grace_period_days",
            "max_prune_batch",
        ];
        make_whole(&mut self.form, &numbers);
    }

    /// What `sent` changes in the settings. Anything of another type than expected is
    /// left out, and each number is brought back within its limits.
    pub fn read(sent: &Value) -> ActiveModel {
        let switch = |name: &str| set_if_present(sent.get(name).and_then(Value::as_bool));
        let whole = |name: &str, least: f64, most: f64| {
            let number = sent.get(name).and_then(Value::as_f64);
            let number = number.filter(|number| number.is_finite());
            set_if_present(number.map(|number| number.trunc().clamp(least, most) as i32))
        };
        let roles = sent.get("protectedRoleIds").and_then(Value::as_array);
        let roles = roles.map(|roles| {
            let ids = roles.iter().filter_map(Value::as_str);
            let ids = ids.filter(|id| is_role_id(id)).take(MOST_PROTECTED_ROLES);
            Some(ids.map(str::to_string).collect::<Vec<_>>())
        });
        let reason = cut_text(text(sent.get("pruneReason")), LONGEST_REASON);
        ActiveModel {
            enabled: switch("enabled"),
            inactive_days: whole("inactiveDays", 7.0, 730.0),
            spectator_window_days: whole("spectatorWindowDays", 1.0, 365.0),
            grace_period_days: whole("gracePeriodDays", 0.0, 365.0),
            protect_staff: switch("protectStaff"),
            protect_boosters: switch("protectBoosters"),
            protected_role_ids: set_if_present(roles),
            max_prune_batch: whole("maxPruneBatch", 1.0, 500.0),
            prune_reason: set_if_present((!reason.is_empty()).then(|| reason.to_string())),
            ..Default::default()
        }
    }
}
