//! `POST /dashboard/{guild_id}/schedules` and `…/schedules/{task_id}`: a task,
//! new or changed.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::task_kinds::{ChannelUse, GIVEAWAY, KINDS, LOCK, MESSAGE, UNLOCK, XP_BOOST};
use base_writing::format::discord_id_in;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TaskDetails {
    pub form: Forms,
}

/// The bounds of a boost, and the hours of the longest: 31 days.
pub const LEAST_MULTIPLIER: f64 = 1.1;
pub const GREATEST_MULTIPLIER: f64 = 5.0;
pub const LONGEST_BOOST: i32 = 31 * 24;
const USUAL_MULTIPLIER: f64 = 2.0;
const USUAL_HOURS: i64 = 48;

/// Discord's own limits.
const LONGEST_MESSAGE: u32 = 2000;
const LONGEST_TITLE: u32 = 256;
const LONGEST_DESCRIPTION: u32 = 4096;

const NAME: &str = "name";
const KIND: &str = "kind";
const CRON: &str = "cron";
const CHANNEL: &str = "target_id";
const TEXT: &str = "message";
const TEMPLATE: &str = "giveaway_template";
const MULTIPLIER: &str = "xp_boost_multiplier";
const HOURS: &str = "xp_boost_hours";
/// What is posted once the channel is closed or open again: the kind it goes
/// with, its field, its example.
const NOTICES: [(&str, &str, &str); 2] = [
    (LOCK, "lock_notice", "schedules_notice_lock_ph"),
    (UNLOCK, "unlock_notice", "schedules_notice_unlock_ph"),
];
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

fn why_boost_refused() -> String {
    let (least, greatest) = (
        LEAST_MULTIPLIER.to_string(),
        GREATEST_MULTIPLIER.to_string(),
    );
    let hours = LONGEST_BOOST.to_string();
    text("schedules_err_xp_boost")
        .replace("{min}", &least)
        .replace("{max}", &greatest)
        .replace("{hours}", &hours)
}

impl TaskDetails {
    pub const NAME: &'static str = "task_details";

    /// Gives the lists their channels and giveaway templates, as `(id, name)`:
    /// before `try_form`.
    pub fn offer(&mut self, channels: Vec<(String, String)>, templates: Vec<(String, String)>) {
        let form = self.forms_mut();
        form.field_choices(CHANNEL, "", channels);
        form.field_choices(TEMPLATE, "", templates);
    }

    /// Shows `task`, as the bot names its parts.
    pub fn show(&mut self, task: &Value) {
        for (field, part) in [
            (NAME, "name"),
            (KIND, "type"),
            (CRON, "cron"),
            (CHANNEL, "targetId"),
            (TEXT, "message"),
            (NOTICES[0].1, "message"),
            (NOTICES[1].1, "message"),
            (TEMPLATE, "giveawayTemplateId"),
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
        let multiplier = task["xpBoostMultiplier"].as_f64();
        let multiplier = multiplier.unwrap_or(USUAL_MULTIPLIER);
        self.add_value(MULTIPLIER, &multiplier.to_string());
        let hours = task["xpBoostHours"].as_i64().unwrap_or(USUAL_HOURS);
        self.add_value(HOURS, &hours.to_string());
    }

    /// What is written: only what a task of this kind has.
    pub fn body(&self) -> Value {
        let kind = self.kind();
        let mut body = json!({
            "name": self.text_of(NAME),
            "type": kind,
            "cron": self.cron(),
            "targetId": null,
            "giveawayTemplateId": null,
            "xpBoostMultiplier": null,
            "xpBoostHours": null,
        });
        if ChannelUse::of(&kind) != ChannelUse::Unused {
            body["targetId"] = json!(self.channel());
        }
        if kind == GIVEAWAY {
            body["giveawayTemplateId"] = self.text_of(TEMPLATE).into();
        }
        if kind == XP_BOOST {
            body["xpBoostMultiplier"] = json!(self.multiplier());
            body["xpBoostHours"] = json!(self.hours());
        }
        if let Some((_, notice, _)) = NOTICES.iter().find(|(of, ..)| *of == kind) {
            body["message"] = self.text_of(notice).into();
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

    fn multiplier(&self) -> Option<f64> {
        self.cleaned(MULTIPLIER)
    }

    fn hours(&self) -> Option<i32> {
        self.cleaned(HOURS)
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
        for (_, notice, example) in NOTICES {
            form.field(
                &TextField::plaintext(notice)
                    .rows(3)
                    .max_length(LONGEST_MESSAGE, ""),
            );
            form.field_placeholder(notice, &text(example));
        }

        let template = text("schedules_form_giveaway_template_placeholder");
        form.field(&ChoiceField::new(TEMPLATE));
        form.field_placeholder(TEMPLATE, &template)
            .field_attr(TEMPLATE, "data-searchable-select", "")
            .field_attr(TEMPLATE, "data-clearable", "")
            .field_attr(TEMPLATE, "data-placeholder", &template)
            .field_attr(TEMPLATE, "data-show-id", "false");

        let why = why_boost_refused();
        form.field(
            &NumericField::float(MULTIPLIER)
                .min(LEAST_MULTIPLIER, &why)
                .max(GREATEST_MULTIPLIER, &why),
        );
        form.field(
            &NumericField::integer(HOURS)
                .min(1.0, &why)
                .max(f64::from(LONGEST_BOOST), &why),
        );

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
        if ChannelUse::of(&kind) == ChannelUse::Required && self.channel().is_none() {
            refused.insert(CHANNEL.to_string(), text("schedules_err_target_required"));
        }
        if kind == GIVEAWAY && self.text_of(TEMPLATE).is_empty() {
            refused.insert(
                TEMPLATE.to_string(),
                text("schedules_err_template_required"),
            );
        }
        if kind == XP_BOOST && (self.multiplier().is_none() || self.hours().is_none()) {
            refused.insert(MULTIPLIER.to_string(), why_boost_refused());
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
