//! `POST /api/admin/activation-codes`: a code that opens Kotbo to a server
//! (`administration::activation_codes::add`). Nothing sent makes a code that
//! never ends.
use runique::{prelude::*, translation::tf};

use super::server_access::{MOST_MINUTES, PERMANENT, kind_in};
use crate::{
    entities::activation_code,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const MINUTES: &str = "duration_minutes";

#[form(schema = activation_code, fields = [access_type, duration_minutes, label])]
pub struct ActivationCode;

impl ActivationCode {
    pub const NAME: &'static str = "activation_code";
}

#[async_trait]
impl RuniqueForm for ActivationCode {
    fn customize(form: &mut Forms) {
        form.field_required("access_type", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "access_type" {
            return true;
        }
        let kind = match self.form.fields()[name].value() {
            "" => PERMANENT,
            sent => match kind_in(sent) {
                Some(kind) => kind,
                None => return refuse(self.forms_mut(), name, "api.access_type_invalid"),
            },
        };
        self.add_value(name, kind);
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        // An access without an end has no length, whatever was sent.
        if self.cleaned::<String>("access_type").as_deref() == Some(PERMANENT) {
            self.add_value(MINUTES, "");
            return Ok(());
        }
        let minutes = self.cleaned::<i32>(MINUTES);
        if minutes.is_some_and(|minutes| (1..=MOST_MINUTES).contains(&minutes)) {
            return Ok(());
        }
        let why = tf("api.access_minutes_invalid", &[MOST_MINUTES]);
        Err(StrMap::from([(MINUTES.to_string(), why)]))
    }
}
