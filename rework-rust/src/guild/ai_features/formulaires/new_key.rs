//! `POST /dashboard/{guild_id}/ai-features/keys/new`: a key of AI, saved by
//! `guild_ai_features::keys::add_sent`. The key itself is no field: it would be written in
//! the logs of the forms.
use runique::{prelude::*, translation::t};

use crate::providers::PROVIDERS;
use base_writing::sent_values::cut_text;
use entities_settings::guild_ai_key;
use form_shared::{
    leave_labels_to_page, refuse, sent_columns::as_typed, settings_parts::field_text,
};

const LABEL: &str = "label";
const PROVIDER: &str = "provider";
const LONGEST_LABEL: usize = 40;

#[form(schema = guild_ai_key, fields = [label, provider])]
pub struct NewKey;

impl NewKey {
    pub const NAME: &'static str = "new_ai_key";
    /// What the page calls the key itself.
    pub const KEY: &'static str = "api_key";
    pub(crate) const LABEL_NEEDED: &'static str = "api.ai_key_label_needed";
    pub(crate) const PROVIDER_UNKNOWN: &'static str = "api.ai_provider_unknown";

    /// The name kept for `sent`; `None` when it is empty.
    pub(crate) fn kept_label(sent: &str) -> Option<String> {
        let label = cut_text(sent.trim(), LONGEST_LABEL);
        (!label.is_empty()).then(|| label.to_string())
    }

    pub(crate) fn provider(&self) -> String {
        self.cleaned(PROVIDER).unwrap_or_default()
    }
}

#[async_trait]
impl RuniqueForm for NewKey {
    fn customize(form: &mut Forms) {
        as_typed(form, &[LABEL, PROVIDER]);
        for (name, why) in [
            (LABEL, Self::LABEL_NEEDED),
            (PROVIDER, Self::PROVIDER_UNKNOWN),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(why).as_ref()));
            }
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(self.forms(), name).to_string();
        match name {
            LABEL => {
                let Some(kept) = Self::kept_label(&sent) else {
                    return refuse(self.forms_mut(), name, Self::LABEL_NEEDED);
                };
                self.add_value(name, &kept);
            }
            PROVIDER if !PROVIDERS.contains(&sent.as_str()) => {
                return refuse(self.forms_mut(), name, Self::PROVIDER_UNKNOWN);
            }
            _ => {}
        }
        true
    }
}
