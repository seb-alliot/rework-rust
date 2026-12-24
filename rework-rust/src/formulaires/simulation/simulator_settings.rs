//! `PATCH /api/dashboard/guilds/{guild_id}/simulation/config`: the settings of
//! the staff simulator (`guild::simulation::configure`).
use runique::prelude::{serde_json::json, *};

use crate::{
    entities::simulation_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const SHORTEST_TIMEOUT: i32 = 30;
const LONGEST_TIMEOUT: i32 = 900;
const MOST_TRAINEE_ROLES: usize = 30;

#[form(
    schema = simulation_config,
    fields = [
        enabled, test_channel_id, step_timeout_seconds, trainee_role_ids
    ]
)]
pub struct SimulatorSettings;

impl SimulatorSettings {
    pub const NAME: &'static str = "simulator";
}

/// A Discord identifier, as the bot accepts them here.
fn is_id(text: &str) -> bool {
    (5..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[async_trait]
impl RuniqueForm for SimulatorSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("step_timeout_seconds", false);
    }

    /// What isn't valid is left as it was: `save` skips a disabled field.
    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            // The sandbox: the only channel a session starts in.
            "test_channel_id" => {
                let channel = self.cleaned::<String>(name);
                if channel.is_some_and(|channel| !is_id(&channel)) {
                    self.disabled(name, true);
                }
            }
            "step_timeout_seconds" => {
                if let Some(seconds) = self.cleaned::<i32>(name) {
                    let seconds = seconds.clamp(SHORTEST_TIMEOUT, LONGEST_TIMEOUT);
                    self.add_value(name, &seconds.to_string());
                }
            }
            "trainee_role_ids" => {
                if let Some(mut roles) = self.cleaned::<Vec<String>>(name) {
                    roles.retain(|role_id| is_id(role_id));
                    roles.truncate(MOST_TRAINEE_ROLES);
                    self.add_value(name, &json!(roles).to_string());
                } else {
                    self.add_value(name, "").disabled(name, true);
                }
            }
            _ => {}
        }
        true
    }
}
