//! The look of the site: its theme, the settings over it, its images and its CSS.
//! The bot writes them and holds their limits.
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{id_sent, written};

const THEME: &str = "theme";
/// The settings over the theme, as `site/appearance.js` keeps them.
const THEME_SETTINGS: &str = "themeSettings";
/// Empty, the site has none of its own.
const OWN: [&str; 4] = ["customCss", "logoUrl", "bannerUrl", "faviconUrl"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SiteLook {
    pub form: Forms,
}

impl SiteLook {
    pub const NAME: &'static str = "site_look";

    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut look: Map<_, _> = OWN
            .iter()
            .map(|name| (ToString::to_string(&name), id_sent(form, name)))
            .collect();
        look.insert(THEME.to_string(), json!(written(form, THEME)));
        // Unreadable, they stay as they are.
        if let Ok(settings) = serde_json::from_str::<Value>(written(form, THEME_SETTINGS)) {
            look.insert(THEME_SETTINGS.to_string(), settings);
        }
        Value::Object(look)
    }
}

impl FormAccess for SiteLook {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in OWN.into_iter().chain([THEME, THEME_SETTINGS]) {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for SiteLook {}
