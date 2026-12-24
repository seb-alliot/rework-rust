//! `POST /dashboard/{guild_id}/module-presets`: a set of modules turned on at
//! once.
use runique::prelude::*;

/// The sets the bot knows.
pub const MODULE_PRESETS: [&str; 3] = ["general", "gaming", "dev"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AppliedModules {
    pub form: Forms,
}

impl AppliedModules {
    pub const NAME: &'static str = "applied_modules";

    pub fn preset(&self) -> String {
        self.cleaned("preset").unwrap_or_default()
    }
}

impl FormAccess for AppliedModules {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let mut preset = ChoiceField::new("preset");
        for name in MODULE_PRESETS {
            preset = preset.add_choice(name, "");
        }
        form.field(&preset);
        form.field_required("preset", true);
    }
}

impl RuniqueForm for AppliedModules {}
