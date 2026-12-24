//! `POST /dashboard/{guild_id}/mcp-settings`: a key an AI assistant connects
//! with. The key itself is made by `guild::mcp_keys::create`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{entities::mcp_api_key::McpKeyPermission, formulaires::shared::refuse};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewKey {
    pub form: Forms,
}

const PERMISSIONS: &str = "permissions";
const LONGEST_NAME: u32 = 64;
/// Ticked when the form opens.
const USUAL: &str = "READ_STATS,READ_MEMBERS,READ_SANCTIONS";

impl NewKey {
    pub const NAME: &'static str = "key";

    pub fn show_usual(&mut self) {
        self.add_value(PERMISSIONS, USUAL);
    }

    /// What it may read or do, without what doesn't exist.
    pub fn permissions(&self) -> Vec<&'static str> {
        self.cleaned_enums::<McpKeyPermission>(PERMISSIONS)
            .iter()
            .map(McpKeyPermission::db_value)
            .collect()
    }

    /// What the route that makes the key reads.
    pub fn body(&self) -> Value {
        json!({
            "name": self.cleaned::<String>("name"),
            "permissions": self.permissions(),
        })
    }
}

impl FormAccess for NewKey {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text("name").max_length(LONGEST_NAME, ""));
        form.field_placeholder("name", &t("dashboard.mcp_form_key_name_placeholder"))
            .field_attr("name", "aria-describedby", "id_key-name-help");
        if let Some(field) = form.field_mut("name") {
            field.set_required(true, Some(&t("api.mcp_key_name_missing")));
        }
        // Drawn by the page, by section.
        form.field(&HiddenField::new(PERMISSIONS));
    }
}

#[async_trait]
impl RuniqueForm for NewKey {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != PERMISSIONS || !self.permissions().is_empty() {
            return true;
        }
        refuse(self.forms_mut(), name, "dashboard.common_reason_select_one")
    }
}
