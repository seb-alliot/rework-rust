//! `POST /api/dashboard/guilds/{guild_id}/simulation/scenarios` and
//! `PUT /api/dashboard/guilds/{guild_id}/simulation/scenarios/{scenario_id}`:
//! an exercise an administrator composes
//! (`guild::simulation::scenarios::create`,
//! `guild::simulation::scenarios::change`). The handler gives `guild_id` and
//! `created_by_id`, and tells the `issues` of the title and of the steps.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::simulation_scenario;
use form_shared::{leave_labels_to_page, refuse};

const LONGEST_TITLE: usize = 120;
const LONGEST_DESCRIPTION: usize = 1000;
const NO_STEPS: &str = "api.scenario_title_or_steps_missing";

#[form(schema = simulation_scenario, fields = [title, description, difficulty, enabled, steps])]
pub struct Scenario;

impl Scenario {
    pub const NAME: &'static str = "scenario";
}

#[async_trait]
impl RuniqueForm for Scenario {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        // An empty title is one of the `issues`.
        for name in ["title", "description", "difficulty"] {
            form.field_required(name, false);
        }
        if let Some(steps) = form.field_mut("steps") {
            steps.set_required(true, Some(t(NO_STEPS).as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "title" | "description" => {
                let longest = if name == "title" {
                    LONGEST_TITLE
                } else {
                    LONGEST_DESCRIPTION
                };
                let text = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut_text(&text, longest));
            }
            "difficulty" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                if !["EASY", "MEDIUM", "HARD"].contains(&sent.as_str()) {
                    self.add_value(name, "MEDIUM");
                }
            }
            "steps" => {
                let steps = self.cleaned::<Value>(name);
                return steps.is_some_and(|steps| steps.is_array())
                    || refuse(&mut self.form, name, NO_STEPS);
            }
            _ => {}
        }
        true
    }
}
