//! What a button sends when there is nothing to fill in: the token of the page, and
//! the name that says the form is this one. Which action it is, the address says.
use runique::prelude::*;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ActionForm {
    pub form: Forms,
}

impl ActionForm {
    /// The same for every action. The pages find the form under `action_form`.
    pub const NAME: &'static str = "action";
}

impl FormAccess for ActionForm {
    impl_form_access!();

    fn register_fields(_form: &mut Forms) {}
}

#[async_trait]
impl RuniqueForm for ActionForm {}
