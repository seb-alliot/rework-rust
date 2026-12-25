//! `POST /dashboard/{guild_id}/security/quick-setup`: the level that sets the
//! filters and the anti-raid at once (`pages::dashboard::security::quick_setup`,
//! which knows the levels and writes the settings of the one picked).
use runique::{prelude::*, translation::t};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ProtectionLevel {
    pub form: Forms,
}

const LEVEL: &str = "preset";

impl ProtectionLevel {
    pub const NAME: &'static str = "protection_level";

    /// Gives the levels to pick from, by their id. After `request.form`, before
    /// `try_form`.
    pub fn offer(&mut self, levels: &[&str]) {
        let levels = levels
            .iter()
            .map(|id| (ToString::to_string(id), String::new()));
        self.forms_mut().field_choices(LEVEL, "", levels.collect());
    }

    pub fn level(&self) -> String {
        self.cleaned(LEVEL).unwrap_or_default()
    }
}

impl FormAccess for ProtectionLevel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&ChoiceField::new(LEVEL));
        if let Some(level) = form.field_mut(LEVEL) {
            level.set_required(true, Some(t("dashboard.common_reason_no_changes").as_ref()));
        }
    }
}

#[async_trait]
impl RuniqueForm for ProtectionLevel {}
