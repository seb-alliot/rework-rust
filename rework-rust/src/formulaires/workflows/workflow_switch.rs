//! `POST /api/dashboard/guilds/{guild_id}/workflows/{workflow_id}/toggle`:
//! turns an automation on or off (`guild::workflows::switch`).
use runique::prelude::*;

use crate::{entities::workflow, formulaires::shared::leave_labels_to_page};

#[form(schema = workflow, fields = [enabled])]
pub struct WorkflowSwitch;

impl WorkflowSwitch {
    pub const NAME: &'static str = "workflow";
}

impl RuniqueForm for WorkflowSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }
}
