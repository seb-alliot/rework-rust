//! `POST /dashboard/{guild_id}/schedules` and `…/schedules/{task_id}`: a task,
//! new or changed.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::writing::format::discord_id_in;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TaskDetails {
    pub form: Forms,
}

pub const MESSAGE: &str = "SEND_MESSAGE";
/// The only task that needs no channel.
pub const BACKUP: &str = "SERVER_BACKUP";

/// What a task does: its name in the list, then in the form.
pub const KINDS: [(&str, &str, &str); 4] = [
    (
        "CHANNEL_RESET",
        "schedules_type_channel_reset",
        "schedules_form_type_reset_option",
    ),
    (
        BACKUP,
        "schedules_type_server_backup",
        "schedules_form_type_backup_option",
    ),
    (
        "DATA_EXPORT",
        "schedules_type_data_export",
        "schedules_form_type_export_option",
    ),
    (MESSAGE, "schx_type_message", "schx_type_message"),
];

/// Discord's own limits.
const LONGEST_MESSAGE: u32 = 2000;
const LONGEST_TITLE: u32 = 256;
const LONGEST_DESCRIPTION: u32 = 4096;

const NAME: &str = "name";
const KIND: &str = "kind";
const CRON: &str = "cron";
const CHANNEL: &str = "target_id";
const TEXT: &str = "message";
const EMBED: [(&str, &str); 4] = [
    ("embed_title", "title"),
    ("embed_description", "description"),
    ("embed_color", "color"),
    ("embed_image", "imageUrl"),
];
const COLOR: &str = "embed_color";
const SWITCHES: [(&str, &str, &str); 2] = [
    ("allow_mentions", "allowMentions", "schx_allow_mentions"),
    ("run_once", "runOnce", "schx_run_once"),
];

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl TaskDetails {
    pub const NAME: &'static str = "task_details";

    /// Gives the list its channels, as `(id, name)`: before `try_form`.
    pub fn offer(&mut self, channels: Vec<(String, String)>) {
        self.forms_mut().field_choices(CHANNEL, "", channels);
    }

    /// Shows `task`, as the bot names its parts.
    pub fn show(&mut self, task: &Value) {
        for (field, part) in [
            (NAME, "name"),
            (KIND, "type"),
            (CRON, "cron"),
            (CHANNEL, "targetId"),
            (TEXT, "message"),
        ] {
            self.add_value(field, task[part].as_str().unwrap_or_default());
        }
        for (field, part) in EMBED {
            let value = task["messageEmbed"][part].as_str();
            self.add_value(field, value.unwrap_or_default());
        }
        for (field, part, _) in SWITCHES {
            self.add_value(field, &(task[part] == true).to_string());
        }
    }

    /// What the bot is sent: only what a task of this kind has.
    pub fn body(&self) -> Value {
        let kind = self.kind();
        let mut body = json!({
            "name": self.text_of(NAME),
            "type": kind,
            "cron": self.cron(),
        });
        if kind != BACKUP {
            body["targetId"] = json!(self.channel());
        }
        if kind == MESSAGE {
            body["message"] = self.text_of(TEXT).into();
            for (field, part) in EMBED {
                body["messageEmbed"][part] = self.text_of(field).into();
            }
            for (field, part, _) in SWITCHES {
                body[part] = self.is_on(field).into();
            }
        }
        body
    }

    pub fn kind(&self) -> String {
        self.text_of(KIND)
    }

    pub fn cron(&self) -> String {
        self.text_of(CRON)
    }

    pub fn embed_color(&self) -> String {
        self.text_of(COLOR)
    }

    pub fn has_embed(&self) -> bool {
        EMBED
            .iter()
            .any(|(field, _)| !self.text_of(field).is_empty())
    }

    fn channel(&self) -> Option<String> {
        discord_id_in(&self.text_of(CHANNEL))
    }

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    fn text_of(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }
}

impl FormAccess for TaskDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text(NAME));
        form.field_required(NAME, true)
            .field_placeholder(NAME, &text("schedules_form_task_name_placeholder"));
        let mut kinds = ChoiceField::new(KIND);
        for (kind, _, label) in KINDS {
            kinds = kinds.add_choice(kind, &text(label));
        }
        form.field(&kinds);
        form.field_required(KIND, true);

        let channel = text("schedules_form_target_channel_placeholder");
        form.field(&ChoiceField::new(CHANNEL));
        form.field_placeholder(CHANNEL, &channel)
            .field_attr(CHANNEL, "data-searchable-select", "")
            .field_attr(CHANNEL, "data-clearable", "")
            .field_attr(CHANNEL, "data-placeholder", &channel)
            .field_attr(CHANNEL, "data-show-id", "false");

        form.field(
            &TextField::plaintext(TEXT)
                .rows(4)
                .max_length(LONGEST_MESSAGE, ""),
        );
        form.field_placeholder(TEXT, &text("schx_message_ph"));
        form.field(&TextField::text("embed_title").max_length(LONGEST_TITLE, ""));
        form.field(
            &TextField::plaintext("embed_description")
                .rows(3)
                .max_length(LONGEST_DESCRIPTION, ""),
        );
        // Drawn by the page, which lets it be left unpicked.
        form.field(&HiddenField::new(COLOR));
        form.field(&TextField::url("embed_image"));
        form.field_placeholder("embed_image", "https://…")
            .field_attr("embed_image", "pattern", "https://.+");
        for (name, _, label) in SWITCHES {
            form.field(&BooleanField::new(name));
            form.field_attr(name, "aria-label", &text(label));
        }

        form.field(&TextField::text(CRON));
        form.field_required(CRON, true)
            .field_placeholder(CRON, &text("schedules_form_cron_placeholder"))
            .field_attr(CRON, "class", "schedule-cron")
            .field_attr(CRON, "aria-describedby", "cron-help");
    }
}

#[async_trait]
impl RuniqueForm for TaskDetails {
    async fn clean(&mut self) -> Result<(), StrMap> {
        let kind = self.kind();
        let mut refused = StrMap::new();
        if kind != BACKUP && self.channel().is_none() {
            refused.insert(CHANNEL.to_string(), text("schedules_err_target_required"));
        }
        // A color alone shows nothing.
        let has_content = [TEXT, "embed_title", "embed_description", "embed_image"]
            .iter()
            .any(|name| !self.text_of(name).is_empty());
        if kind == MESSAGE && !has_content {
            refused.insert(TEXT.to_string(), text("schx_need_content"));
        }
        if refused.is_empty() {
            Ok(())
        } else {
            Err(refused)
        }
    }
}
