//! `POST /api/dashboard/guilds/{guild_id}/raid-protection/file-rules`: the
//! files a channel or a category accepts or refuses
//! (`guild::raid_protection::file_rules::write`, which gives `guild_id` and
//! `target_type`).
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    translation::t,
};

use crate::{
    entities::file_filter_rule,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const MOST_EXTENSIONS: usize = 50;
const LONGEST_EXTENSION: usize = 10;

/// The extensions a rule names together, as the bot knows them.
const GROUPS: [&str; 6] = [
    "EXECUTABLES",
    "IMAGES",
    "VIDEOS",
    "AUDIO",
    "ARCHIVES",
    "DOCUMENTS",
];

#[form(schema = file_filter_rule, fields = [target_id, mode, groups, extensions])]
pub struct FileRule;

impl FileRule {
    pub const NAME: &'static str = "file_rule";
}

/// The extensions of a list, or of a text that separates them with commas or
/// spaces: in lower case, without their dot, each once.
fn extensions_in(sent: &str) -> Vec<String> {
    let written: Vec<String> = match serde_json::from_str::<Vec<Value>>(sent) {
        Ok(list) => list
            .into_iter()
            .filter_map(|extension| match extension {
                Value::String(extension) => Some(extension),
                // `7` alone is an extension like another.
                Value::Number(extension) => Some(extension.to_string()),
                _ => None,
            })
            .collect(),
        Err(_) => sent
            .split(|letter: char| letter == ',' || letter.is_whitespace())
            .map(str::to_string)
            .collect(),
    };
    let mut known = HashSet::new();
    written
        .into_iter()
        .filter_map(|extension| {
            let extension = extension.trim().to_lowercase();
            let extension = extension.strip_prefix('.').unwrap_or(&extension);
            let is_one = (1..=LONGEST_EXTENSION).contains(&extension.len())
                && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
            is_one.then(|| extension.to_string())
        })
        .filter(|extension| known.insert(extension.clone()))
        .take(MOST_EXTENSIONS)
        .collect()
}

#[async_trait]
impl RuniqueForm for FileRule {
    fn customize(form: &mut Forms) {
        // Typed as a text too, where the column only takes a list.
        form.field(&TextField::text("extensions"));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(target) = form.field_mut("target_id") {
            let why = t("api.file_rule_channel_not_found");
            target.set_required(true, Some(why.as_ref()));
        }
        form.field_required("mode", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "mode" if self.cleaned::<String>(name).as_deref() != Some("WHITELIST") => {
                self.add_value(name, "BLACKLIST");
            }
            "groups" => {
                let mut groups = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                groups.retain(|group| GROUPS.contains(&group.as_str()));
                self.add_value(name, &json!(groups).to_string());
            }
            "extensions" => {
                let extensions = extensions_in(self.form.fields()[name].value());
                self.add_value(name, &json!(extensions).to_string());
            }
            _ => {}
        }
        true
    }
}
