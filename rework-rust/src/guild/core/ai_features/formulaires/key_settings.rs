//! `POST /dashboard/{guild_id}/ai-features/keys/{key_id}/limits` and `…/model`: what a key
//! of AI may use, saved by `guild_ai_features::keys`.
use std::ops::RangeInclusive;

use runique::{prelude::*, translation::t};

use entities_settings::guild_ai_key;
use form_shared::{
    leave_labels_to_page, refuse, sent_columns::as_typed, settings_parts::field_text,
};

const MODEL: &str = "model";
const LONGEST_MODEL: usize = 100;

#[form(schema = guild_ai_key, fields = [hourly_limit, monthly_limit])]
pub struct KeyLimits;

impl KeyLimits {
    pub const NAME: &'static str = "ai_key_limits";
    pub(crate) const INVALID: &'static str = "api.ai_limit_invalid";
    pub(crate) const HOURLY: RangeInclusive<i32> = 1..=5000;
    /// 0 limits nothing.
    pub(crate) const MONTHLY: RangeInclusive<i32> = 0..=1_000_000;
}

#[async_trait]
impl RuniqueForm for KeyLimits {
    fn customize(form: &mut Forms) {
        let invalid = t(Self::INVALID);
        for (name, limits) in [
            ("hourly_limit", Self::HOURLY),
            ("monthly_limit", Self::MONTHLY),
        ] {
            let field = NumericField::integer(name)
                .min_i64(i64::from(*limits.start()), &invalid)
                .max_i64(i64::from(*limits.end()), &invalid);
            form.field(&field);
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(invalid.as_ref()));
            }
        }
        leave_labels_to_page(form);
    }
}

#[form(schema = guild_ai_key, fields = [model])]
pub struct KeyModel;

impl KeyModel {
    pub const NAME: &'static str = "ai_key_model";
    pub(crate) const INVALID: &'static str = "api.ai_model_invalid";

    /// Whether `name` may be the one of a model: it is sent to the provider.
    pub(crate) fn is_valid(name: &str) -> bool {
        let is_allowed = |letter: u8| letter.is_ascii_alphanumeric() || b"_./:~-".contains(&letter);
        (1..=LONGEST_MODEL).contains(&name.len()) && name.bytes().all(is_allowed)
    }
}

#[async_trait]
impl RuniqueForm for KeyModel {
    fn customize(form: &mut Forms) {
        as_typed(form, &[MODEL]);
        if let Some(field) = form.field_mut(MODEL) {
            field.set_required(true, Some(t(Self::INVALID).as_ref()));
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != MODEL {
            return true;
        }
        let sent = field_text(self.forms(), name).trim().to_string();
        if !Self::is_valid(&sent) {
            return refuse(self.forms_mut(), name, Self::INVALID);
        }
        self.add_value(name, &sent);
        true
    }
}
