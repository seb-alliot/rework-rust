//! `POST /dashboard/{guild_id}/security/filters/servers/file-rules`: the files a
//! channel or a category accepts or refuses
//! (`pages::dashboard::security::server_filters`).
use runique::{prelude::*, translation::t};

use super::file_lists::families;
use crate::{
    common::response::Failure,
    entities::file_filter_rule,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
    guild::{
        access::InGuild,
        raid_protection::file_rules::{self, NewRule, extensions_in},
    },
};

#[form(schema = file_filter_rule, fields = [target_id, mode, groups, extensions])]
pub struct FileRule;

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl FileRule {
    pub const NAME: &'static str = "file_rule";
    pub const GROUPS: &'static str = "groups";

    /// Gives the channels and the categories to pick from, as `(id, name)`.
    pub fn offer(&mut self, targets: Vec<(String, String)>) {
        self.forms_mut().field_choices("target_id", "", targets);
    }

    pub async fn write(&self, engine: &AEngine, member: &InGuild) -> Result<(), Failure> {
        let rule = NewRule {
            target_id: self.cleaned("target_id").unwrap_or_default(),
            is_whitelist: self.cleaned::<String>("mode").as_deref() == Some("WHITELIST"),
            groups: self.cleaned_enums(Self::GROUPS),
            extensions: extensions_in(&self.cleaned::<String>("extensions").unwrap_or_default()),
        };
        file_rules::write(engine, member, rule).await
    }
}

#[async_trait]
impl RuniqueForm for FileRule {
    fn customize(form: &mut Forms) {
        // Picked and typed, where the columns take lists.
        form.field(&families(Self::GROUPS));
        form.field(&TextField::text("extensions"));
        leave_labels_to_page(form);
        for name in ["target_id", "mode", Self::GROUPS, "extensions"] {
            form.field_required(name, false);
        }
        let modes = [
            ("BLACKLIST", "sff_blacklist"),
            ("WHITELIST", "sff_whitelist"),
        ];
        let modes = modes.map(|(mode, label)| (mode.to_string(), text(label)));
        form.field_choices("mode", "", modes.to_vec());

        let choose = text("sff_choose");
        form.field_placeholder("target_id", &choose)
            .field_attr("target_id", "data-searchable-select", "")
            .field_attr("target_id", "data-clearable", "")
            .field_attr("target_id", "data-placeholder", &choose)
            .field_attr("target_id", "data-show-id", "false");
        let extensions = text("sff_extra_ext_ph");
        form.field_placeholder("extensions", &extensions)
            .field_attr("extensions", "aria-label", &extensions);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "target_id" && self.cleaned::<String>(name).is_none_or(|id| id.is_empty()) {
            let why = format!("{} : {}", text("sff_target"), text("sff_choose"));
            return refuse_saying(self.forms_mut(), name, why);
        }
        true
    }
}
