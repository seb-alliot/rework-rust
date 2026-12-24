//! `POST /dashboard/{guild_id}/backups/import`: a copy that was exported, sent
//! as a file. It isn't kept here: the bot, which checks what it holds, takes it.
use runique::{
    forms::fields::BinaryField,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::LONGEST_NAME;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ImportedBackup {
    pub form: Forms,
}

const FILE: &str = "file";
/// The bot's own limit.
const LARGEST: u64 = 8 * 1024 * 1024;

impl ImportedBackup {
    pub const NAME: &'static str = "imported_backup";

    /// What the bot is sent: the text of the file, and its name if one was given.
    pub fn body(&self) -> Value {
        let file = self.cleaned::<Vec<u8>>(FILE).unwrap_or_default();
        let file = String::from_utf8_lossy(&file);
        let mut body = json!({ "file": file.trim_start_matches('\u{feff}') });
        if let Some(name) = self.cleaned::<String>("name") {
            body["name"] = name.into();
        }
        body
    }
}

impl FormAccess for ImportedBackup {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&BinaryField::new(FILE).required().max_size(LARGEST));
        form.field_attr(FILE, "accept", ".json,application/json");
        form.field(&TextField::text("name").max_length(LONGEST_NAME, ""));
        form.field_placeholder("name", &t("dashboard.backups_field_name_ph"));
    }
}

impl RuniqueForm for ImportedBackup {}
