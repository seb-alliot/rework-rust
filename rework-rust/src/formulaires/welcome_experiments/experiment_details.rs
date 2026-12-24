//! `POST /api/dashboard/guilds/{guild_id}/welcome-experiments` and
//! `PATCH /api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}`:
//! an A/B test of the welcome (`guild::welcome_experiments::create`,
//! `guild::welcome_experiments::change`). The route gives `guild_id`,
//! `created_by_id` and the `variants` it read.
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::welcome_experiment,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;
const LONGEST_HYPOTHESIS: usize = 500;
/// Who is still there after 1, 7 or 30 days, or who wrote in their first week.
const METRICS: [&str; 4] = ["retained_d1", "retained_d7", "retained_d30", "activated_d7"];
const USUAL_METRIC: &str = "retained_d7";

#[form(schema = welcome_experiment, fields = [name, hypothesis, primary_metric])]
pub struct ExperimentDetails;

impl ExperimentDetails {
    pub const NAME: &'static str = "experiment";
}

#[async_trait]
impl RuniqueForm for ExperimentDetails {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(t("api.welcome_test_nameless").as_ref()));
        }
        form.field_required("primary_metric", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        match name {
            "name" => {
                self.add_value(name, cut(&sent, LONGEST_NAME));
            }
            "hypothesis" => {
                self.add_value(name, cut(&sent, LONGEST_HYPOTHESIS));
            }
            "primary_metric" if !METRICS.contains(&sent.as_str()) => {
                self.add_value(name, USUAL_METRIC);
            }
            _ => {}
        }
        true
    }
}
