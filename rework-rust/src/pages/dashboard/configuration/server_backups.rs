//! `/dashboard/{guild_id}/backups`: the copies of the server's roles, channels
//! and settings. What is being written is in the address (`?new=1`, `?import=1`).
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::backups;
use crate::pages::dashboard::shared::route_answers::read_long_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::SelectOption,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day, decimal, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/server_backups.html";
const PATH: &str = "/backups";
/// The bot's own limit.
const LONGEST_NAME: u32 = 100;
const DAYS_OF_MESSAGES: [u32; 7] = [1, 3, 7, 15, 30, 60, 90];
const USUAL_DAYS: u32 = 15;

const TEXTS: &[&str] = &[
    "backups_create_modal_title",
    "backups_create_submit",
    "backups_creating_desc",
    "backups_empty_btn",
    "backups_empty_desc",
    "backups_empty_title",
    "backups_export_btn",
    "backups_field_desc",
    "backups_field_desc_ph",
    "backups_field_file",
    "backups_field_include",
    "backups_field_name",
    "backups_field_name_optional",
    "backups_field_name_ph",
    "backups_import_modal_title",
    "backups_import_section_btn",
    "backups_import_section_desc",
    "backups_import_section_title",
    "backups_import_submit",
    "backups_messages_days",
    "backups_new_btn",
    "backups_opt_messages_default_off",
    "backups_page_desc",
    "backups_page_title",
    "backups_preset_badge",
    "backups_restore_btn",
    "backups_restore_toast",
    "common_cancel",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
];

/// What a new backup holds besides the messages, by the bot's names.
const PARTS: [(&str, &str); 6] = [
    ("includeMembers", "backups_opt_members"),
    ("includeRoles", "backups_opt_roles"),
    ("includeChannels", "backups_opt_channels"),
    ("includeEmojis", "backups_opt_emojis"),
    ("includeStickers", "backups_opt_stickers"),
    ("includeKotbo", "backups_opt_kotbo"),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    import: Option<String>,
}

/// A backup, as the bot answers it. Its content, which can be heavy, isn't read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    id: String,
    name: String,
    description: Option<String>,
    server_name: String,
    server_icon: Option<String>,
    created_at: DateTime<Utc>,
    created_by_username: String,
    #[serde(default)]
    is_preset: bool,
    roles_count: i64,
    channels_count: i64,
    members_count: i64,
    emojis_count: i64,
    stickers_count: i64,
    size_bytes: i64,
    include_messages: bool,
    include_members: bool,
    include_roles: bool,
    include_channels: bool,
    include_emojis: bool,
    include_stickers: bool,
}

/// What `pages/dashboard/configuration/server_backups.html` shows.
#[derive(Serialize)]
struct BackupsPage {
    may_manage: bool,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    backups: Option<Vec<Card>>,
    form: Option<Form>,
    is_importing: bool,
    longest_name: u32,
    text: Texts,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    description: Option<String>,
    server: String,
    icon_url: Option<String>,
    date: String,
    author: String,
    is_preset: bool,
    facts: Vec<Fact>,
    parts: Vec<String>,
    restore_question: String,
    delete_question: String,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Form {
    parts: Vec<Part>,
    days: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Part {
    name: &'static str,
    label: String,
}

pub async fn backups(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, backups, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_long_answer::<Vec<Backup>>(backups::read(visit.engine(), visit.member.clone())),
        visit.timezone(&engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let may_write = backups.is_some();
    let page = BackupsPage {
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        backups: backups.map(|backups| {
            backups
                .into_iter()
                .map(|backup| {
                    let date = day(&backup.created_at, &zone);
                    backup.shown(date)
                })
                .collect()
        }),
        is_importing: may_write && asked.import.is_some(),
        form: (may_write && asked.new.is_some()).then(Form::empty),
        longest_name: LONGEST_NAME,
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "backups", &page).await)
}

impl Backup {
    fn shown(self, date: String) -> Card {
        let named = |name: &str| text_with(name, &[("name", &self.name)]);
        let fact = |icon, name: &str, count: i64| Fact {
            icon,
            label: text_with(name, &[("count", &number(count))]),
        };
        Card {
            restore_question: format!(
                "{}\n\n{}",
                named("backups_restore_confirm"),
                text("backups_restore_warning")
            ),
            delete_question: format!(
                "{}\n\n{}",
                named("backups_delete_confirm"),
                text("backups_irreversible")
            ),
            facts: vec![
                fact("award", "backups_count_roles", self.roles_count),
                fact("hash", "backups_count_channels", self.channels_count),
                fact("user", "backups_count_members", self.members_count),
                fact("smile", "backups_count_emojis", self.emojis_count),
                Fact {
                    icon: "sticker",
                    label: text_with(
                        "backups_count_stickers",
                        &[
                            ("count", &number(self.stickers_count)),
                            ("size", &size_of(self.size_bytes)),
                        ],
                    ),
                },
            ],
            parts: [
                (self.include_messages, "backups_opt_messages"),
                (self.include_members, "backups_opt_members"),
                (self.include_roles, "backups_opt_roles"),
                (self.include_channels, "backups_opt_channels"),
                (self.include_emojis, "backups_opt_emojis"),
                (self.include_stickers, "backups_opt_stickers"),
            ]
            .into_iter()
            .filter(|(is_included, _)| *is_included)
            .map(|(_, name)| text(name))
            .collect(),
            author: text_with("backups_author", &[("user", &self.created_by_username)]),
            id: self.id,
            name: self.name,
            description: self.description.filter(|text| !text.is_empty()),
            server: self.server_name,
            icon_url: self.server_icon,
            is_preset: self.is_preset,
            date,
        }
    }
}

impl Form {
    fn empty() -> Self {
        Self {
            parts: PARTS
                .iter()
                .map(|(name, label)| Part {
                    name,
                    label: text(label),
                })
                .collect(),
            days: DAYS_OF_MESSAGES
                .iter()
                .map(|days| SelectOption {
                    value: days.to_string(),
                    label: text_with(
                        "backups_messages_days_option",
                        &[("count", &days.to_string())],
                    ),
                    picked: *days == USUAL_DAYS,
                })
                .collect(),
        }
    }
}

/// `1,5 MB`.
fn size_of(bytes: i64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for larger in ["KB", "MB", "GB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = larger;
    }
    format!("{} {unit}", decimal(size, 2))
}
