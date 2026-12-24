//! `POST /dashboard/{guild_id}/billing`: the plan to pay for, by the month or by
//! the year.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PlanCheckout {
    pub form: Forms,
}

impl PlanCheckout {
    pub const NAME: &'static str = "plan_checkout";

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        let text_of = |name: &str| self.cleaned::<String>(name).unwrap_or_default();
        let mut body = json!({
            "plan": text_of("plan"),
            "interval": text_of("interval"),
        });
        let code = text_of("referral_code").to_uppercase();
        if !code.is_empty() {
            body["referralCode"] = code.into();
        }
        body
    }
}

impl FormAccess for PlanCheckout {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // The button of each plan.
        form.field(&HiddenField::new("plan"));
        form.field_required("plan", true);
        form.field(
            &ChoiceField::new("interval")
                .add_choice("month", "")
                .add_choice("year", ""),
        );
        form.field_required("interval", true);
        form.field(&TextField::text("referral_code"));
    }
}

impl RuniqueForm for PlanCheckout {}
