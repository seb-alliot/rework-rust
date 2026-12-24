//! `PATCH /api/dashboard/guilds/{guild_id}/ghost-members/config`: who counts as
//! inactive, and who is never kicked
//! (`guild::members::ghost_members::configure`). `protectedRoleIds` goes as a
//! JSON list.
use runique::prelude::{serde_json::json, *};

use crate::{
    common::sent_values::cut,
    entities::ghost_analyzer_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const MOST_PROTECTED_ROLES: usize = 50;
const LONGEST_REASON: usize = 400;

#[form(
    schema = ghost_analyzer_config,
    fields = [
        enabled, inactive_days, spectator_window_days, grace_period_days, protect_staff,
        protect_boosters, protected_role_ids, max_prune_batch, prune_reason
    ]
)]
pub struct GhostMembersSettings;

impl GhostMembersSettings {
    pub const NAME: &'static str = "settings";
}

/// A role's identifier, as the bot accepts one here.
fn is_role_id(id: &str) -> bool {
    (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

#[async_trait]
impl RuniqueForm for GhostMembersSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, these stay as they are.
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let (least, most) = match name {
            "inactive_days" => (7, 730),
            "spectator_window_days" => (1, 365),
            "grace_period_days" => (0, 365),
            "max_prune_batch" => (1, 500),
            "protected_role_ids" => {
                if let Some(mut roles) = self.cleaned::<Vec<String>>(name) {
                    roles.retain(|id| is_role_id(id));
                    roles.truncate(MOST_PROTECTED_ROLES);
                    self.add_value(name, &json!(roles).to_string());
                }
                return true;
            }
            "prune_reason" => {
                let reason = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut(&reason, LONGEST_REASON));
                return true;
            }
            _ => return true,
        };
        if let Some(number) = self.cleaned::<i32>(name) {
            self.add_value(name, &number.clamp(least, most).to_string());
        }
        true
    }
}
