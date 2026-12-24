//! `PUT /api/admin/guilds/{guild_id}/plan`: a server's plan set by hand
//! (`administration::servers::billing`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
    guild::modules::plan::PLANS,
};

/// `reason` goes to the audit log, not to the server.
#[form(schema = guild, fields = [plan])]
pub struct ServerPlan;

impl ServerPlan {
    /// `save` changes the server of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
}

fn plan_unknown() -> String {
    tf("api.plan_unknown", &[PLANS.join(", ")])
}

#[async_trait]
impl RuniqueForm for ServerPlan {
    fn customize(form: &mut Forms) {
        if let Some(plan) = form.field_mut("plan") {
            plan.set_required(true, Some(&plan_unknown()));
        }
        form.field(&TextField::text("reason").placeholder(&t("dashboard.cns_bil_reason_ph")));
        leave_labels_to_page(form);
    }

    /// An unknown plan isn't taken for the free one: a slip must not close a
    /// customer's modules.
    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "plan" {
            let plan = self.form.fields()[name].value().to_uppercase();
            if !PLANS.contains(&plan.as_str()) {
                return refuse_saying(self.forms_mut(), name, plan_unknown());
            }
            self.add_value(name, &plan);
        }
        true
    }
}
