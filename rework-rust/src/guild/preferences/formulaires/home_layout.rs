//! `POST /dashboard/{guild_id}/home/layout/save`: the layout of the home page, as
//! `home.js` holds it (`guild::preferences::save_preferences`).
use runique::{
    prelude::{
        serde_json::{Value, from_str},
        *,
    },
    translation::t,
};

use form_shared::settings_parts::field_text;

const LAYOUT: &str = "layout";

/// A list of blocks written as JSON; empty for the usual layout.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct HomeLayout {
    pub form: Forms,
}

impl HomeLayout {
    pub const NAME: &'static str = "home_layout";

    /// `None` for the usual one.
    pub fn sent(&self) -> Option<Value> {
        from_str(field_text(&self.form, LAYOUT)).ok()
    }
}

impl FormAccess for HomeLayout {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(LAYOUT));
    }
}

#[async_trait]
impl RuniqueForm for HomeLayout {
    /// What can't be read isn't the usual layout.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let is_readable = self.sent().is_some_and(|layout| layout.is_array());
        if is_readable || field_text(&self.form, LAYOUT).is_empty() {
            return Ok(());
        }
        let why = t("api.preferences_invalid").into_owned();
        Err(StrMap::from([(LAYOUT.to_string(), why)]))
    }
}
