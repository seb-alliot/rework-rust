//! `POST /api/dashboard/guilds/{guild_id}/workflows` and
//! `PUT /api/dashboard/guilds/{guild_id}/workflows/{workflow_id}`: an
//! automation of the server (`guild::workflows::create`,
//! `guild::workflows::change`). The route gives `guild_id`, `created_by_id`, the
//! `graph` the bot accepted and what it starts on.
use runique::prelude::*;

use base::common::web::sent_values::cut_text;
use entities_automations::workflow;
use form_shared::leave_labels_to_page;

const LONGEST_NAME: usize = 100;
const LONGEST_DESCRIPTION: usize = 500;
const USUAL_NAME: &str = "Workflow";

#[form(schema = workflow, fields = [name, description, enabled])]
pub struct WorkflowDetails;

impl WorkflowDetails {
    pub const NAME: &'static str = "workflow";
}

#[async_trait]
impl RuniqueForm for WorkflowDetails {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        form.field_required("name", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        match name {
            "name" if sent.is_empty() => {
                self.add_value(name, USUAL_NAME);
            }
            "name" => {
                self.add_value(name, cut_text(&sent, LONGEST_NAME));
            }
            "description" => {
                self.add_value(name, cut_text(&sent, LONGEST_DESCRIPTION));
            }
            _ => {}
        }
        true
    }
}
