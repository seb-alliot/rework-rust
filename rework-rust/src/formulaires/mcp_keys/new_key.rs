//! `POST /api/dashboard/guilds/{guild_id}/mcp-keys`: a key an AI assistant
//! connects with (`guild::mcp_keys::create`). `permissions` goes as a JSON list.
//! The handler makes the key itself, and gives its hash with `add_value`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    entities::mcp_api_key::{self, McpKeyPermission},
    formulaires::shared::{leave_labels_to_page, refuse},
};

#[form(schema = mcp_api_key, fields = [name, permissions])]
pub struct NewKey;

impl NewKey {
    pub const NAME: &'static str = "key";
}

#[async_trait]
impl RuniqueForm for NewKey {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        // What a key reads when nothing is chosen.
        let usual = json!(["READ_STATS", "READ_MEMBERS", "READ_SANCTIONS"]);
        if let Some(field) = form.field_mut("permissions") {
            field.set_value(&usual.to_string());
        }
        if let Some(field) = form.field_mut("name") {
            field.set_required(true, Some(&t("api.mcp_key_name_missing")));
        }
    }

    /// The unknown permissions are left out.
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "permissions" {
            return true;
        }
        let Some(sent) = self.cleaned::<Vec<String>>(name) else {
            return refuse(self.forms_mut(), name, "api.mcp_key_permissions_invalid");
        };
        let kept: Vec<&str> = sent
            .iter()
            .filter_map(|name| name.parse::<McpKeyPermission>().ok())
            .map(|permission| permission.db_value())
            .collect();
        self.add_value(name, &json!(kept).to_string());
        true
    }
}
