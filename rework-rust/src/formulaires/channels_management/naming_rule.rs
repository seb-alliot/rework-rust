//! `POST …/channels-management/auto-thread/rules/{config_id}/naming/{row}`: a rule that
//! names the threads opened by themselves, one of a list. By hand: the bot keeps the
//! list with the other settings, and checks the patterns.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::refuse;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NamingRule {
    pub form: Forms,
}

pub const NAMED_BY: [(&str, &str); 4] = [
    ("template", "at_rule_template"),
    ("first_line", "at_rule_first_line"),
    ("embed_title", "at_rule_embed_title"),
    ("regex", "at_rule_regex"),
];
/// Those that ask for a text.
pub const WITH_VALUE: [&str; 2] = ["template", "regex"];
pub const LONGEST_RULE: u32 = 100;

const KIND: &str = "type";
const VALUE: &str = "value";

impl NamingRule {
    pub const NAME: &'static str = "naming_rule";

    fn has_value(&self) -> bool {
        let kind = self.cleaned::<String>(KIND).unwrap_or_default();
        WITH_VALUE.contains(&kind.as_str())
    }

    /// The rule, as the bot keeps it.
    pub fn body(&self) -> Value {
        let mut body = json!({ KIND: self.cleaned::<String>(KIND).unwrap_or_default() });
        if self.has_value() {
            body[VALUE] = self.cleaned::<String>(VALUE).unwrap_or_default().into();
        }
        body
    }
}

impl FormAccess for NamingRule {
    impl_form_access!();

    // Drawn by the page, once for each rule.
    fn register_fields(form: &mut Forms) {
        let mut kinds = ChoiceField::new(KIND).required();
        for (value, _) in NAMED_BY {
            kinds = kinds.add_choice(value, "");
        }
        form.field(&kinds);
        form.field(&TextField::plaintext(VALUE).max_length(LONGEST_RULE, ""));
    }
}

#[async_trait]
impl RuniqueForm for NamingRule {
    async fn clean_field(&mut self, name: &str) -> bool {
        let is_missing =
            name == VALUE && self.has_value() && self.cleaned::<String>(VALUE).is_none();
        !is_missing
            || refuse(
                self.forms_mut(),
                VALUE,
                "dashboard.at_err_naming_rule_value_required",
            )
    }
}
