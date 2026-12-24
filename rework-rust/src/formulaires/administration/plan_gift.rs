//! `POST /api/admin/guilds/{guild_id}/billing/gift`: a plan offered to a server
//! for a while (`administration::servers::gift::give`). The server goes back to
//! the free plan by itself.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use crate::{
    entities::billing_gift,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying},
    guild::modules::plan::{FREE, PLANS},
};

/// How long a gift may last, in months.
const LENGTHS: [i32; 4] = [1, 3, 6, 12];
const LENGTH_INVALID: &str = "api.gift_length_invalid";

#[form(schema = billing_gift, fields = [plan, months, note])]
pub struct PlanGift;

impl PlanGift {
    pub const NAME: &'static str = "gift";
}

/// Names the plans that are paid for.
fn plan_unknown() -> String {
    let paid: Vec<&str> = PLANS.into_iter().filter(|plan| *plan != FREE).collect();
    tf("api.plan_unknown", &[paid.join(", ")])
}

#[async_trait]
impl RuniqueForm for PlanGift {
    fn customize(form: &mut Forms) {
        if let Some(plan) = form.field_mut("plan") {
            plan.set_required(true, Some(&plan_unknown()));
        }
        if let Some(months) = form.field_mut("months") {
            months.set_required(true, Some(&t(LENGTH_INVALID)));
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "plan" => {
                let plan = self.form.fields()[name].value().to_uppercase();
                if plan == FREE || !PLANS.contains(&plan.as_str()) {
                    return refuse_saying(self.forms_mut(), name, plan_unknown());
                }
                self.add_value(name, &plan);
                true
            }
            "months" => {
                let months = self.cleaned::<i32>(name);
                months.is_some_and(|months| LENGTHS.contains(&months))
                    || refuse(self.forms_mut(), name, LENGTH_INVALID)
            }
            _ => true,
        }
    }
}
