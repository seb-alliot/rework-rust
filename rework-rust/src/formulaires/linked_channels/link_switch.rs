//! `POST /dashboard/{guild_id}/channel-links/{link_id}/switch` and
//! `…/members/{member_id}/enabled`: turns a link, or one of its channels, on or off.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::formulaires::shared::settings_parts::{ON, toggle, written};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct LinkSwitch {
    pub form: Forms,
}

impl LinkSwitch {
    pub const NAME: &'static str = "link_switch";

    pub fn body(&self) -> Value {
        json!({ "enabled": written(&self.form, "enabled") == ON })
    }
}

impl FormAccess for LinkSwitch {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        toggle(form, "enabled");
    }
}

#[async_trait]
impl RuniqueForm for LinkSwitch {}
