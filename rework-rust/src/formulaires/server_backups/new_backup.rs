//! `POST /dashboard/{guild_id}/backups`: what a new copy of the server holds.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewBackup {
    pub form: Forms,
}

/// The bot's own limit.
pub const LONGEST_NAME: u32 = 100;
const DAYS_OF_MESSAGES: [u32; 7] = [1, 3, 7, 15, 30, 60, 90];
const USUAL_DAYS: u32 = 15;
const DAYS: &str = "messages_days";
pub const MESSAGES: &str = "include_messages";

/// What it holds besides the messages: the field, the bot's name and the text.
pub const PARTS: [(&str, &str, &str); 6] = [
    ("include_members", "includeMembers", "backups_opt_members"),
    ("include_roles", "includeRoles", "backups_opt_roles"),
    (
        "include_channels",
        "includeChannels",
        "backups_opt_channels",
    ),
    ("include_emojis", "includeEmojis", "backups_opt_emojis"),
    (
        "include_stickers",
        "includeStickers",
        "backups_opt_stickers",
    ),
    ("include_kotbo", "includeKotbo", "backups_opt_kotbo"),
];

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl NewBackup {
    pub const NAME: &'static str = "new_backup";

    /// Everything but the messages.
    pub fn show_usual(&mut self) {
        for (name, ..) in PARTS {
            self.add_value(name, "true");
        }
        self.add_value(DAYS, &USUAL_DAYS.to_string());
    }

    pub fn holds(&self, part: &str) -> bool {
        self.cleaned(part).unwrap_or_default()
    }

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        let text_of = |name: &str| self.cleaned::<String>(name).unwrap_or_default();
        let mut body = json!({
            "name": text_of("name"),
            "description": text_of("description"),
            "includeMessages": self.holds(MESSAGES),
            "messagesDays": text_of(DAYS).parse::<u32>().unwrap_or(USUAL_DAYS),
        });
        for (field, part, _) in PARTS {
            body[part] = self.holds(field).into();
        }
        body
    }
}

impl FormAccess for NewBackup {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text("name").max_length(LONGEST_NAME, ""));
        form.field_placeholder("name", &text("backups_field_name_ph"));
        form.field(&TextField::text("description"));
        form.field_placeholder("description", &text("backups_field_desc_ph"));
        form.field(&BooleanField::new(MESSAGES));
        for (name, ..) in PARTS {
            form.field(&BooleanField::new(name));
        }
        let mut days = ChoiceField::new(DAYS);
        for count in DAYS_OF_MESSAGES {
            let count = count.to_string();
            let label = text("backups_messages_days_option").replace("{count}", &count);
            days = days.add_choice(&count, &label);
        }
        form.field(&days);
    }
}

impl RuniqueForm for NewBackup {}
