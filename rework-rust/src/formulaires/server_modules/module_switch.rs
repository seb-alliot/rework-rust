//! `POST /dashboard/{guild_id}/modules/{module_id}`: turns a module on or off.
use runique::prelude::*;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ModuleSwitch {
    pub form: Forms,
}

impl ModuleSwitch {
    pub const NAME: &'static str = "module_switch";
    pub const ON: &'static str = "active";
    pub const OFF: &'static str = "inactive";

    pub fn status(&self) -> String {
        self.cleaned("status").unwrap_or_default()
    }
}

impl FormAccess for ModuleSwitch {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(
            &ChoiceField::new("status")
                .add_choice(Self::ON, "")
                .add_choice(Self::OFF, ""),
        );
        form.field_required("status", true);
    }
}

impl RuniqueForm for ModuleSwitch {}
