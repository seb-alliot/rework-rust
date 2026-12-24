//! `/dashboard/{guild_id}/backups`: the copies of the server's roles, channels
//! and settings. What is being written is in the address (`?new=1`, `?import=1`).
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use crate::common::response::Failure;
use crate::formulaires::server_backups::{ImportedBackup, MESSAGES, NewBackup, PARTS};
use crate::guild::backups;
use crate::pages::dashboard::shared::route_answers::{
    path_with, read_long_answer, read_long_answer_or_say,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{check_action, is_from_htmx, moved_to, refused, saying},
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        translated_texts::{Texts, day, decimal, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/server_backups.html";
/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/configuration/_server_backups_content.html";
const PATH: &str = "/backups";

const TEXTS: &[&str] = &[
    "backups_create_modal_title",
    "backups_create_submit",
    "backups_creating_desc",
    "backups_empty_btn",
    "backups_empty_desc",
    "backups_empty_title",
    "backups_export_btn",
    "backups_field_desc",
    "backups_field_file",
    "backups_field_include",
    "backups_field_name",
    "backups_field_name_optional",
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
    "common_cancel",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    import: Option<String>,
}

/// The form that was refused, drawn again with what it says.
enum Sent {
    New(NewBackup),
    Import(ImportedBackup),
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
    /// Of the exports, which the browser downloads from the bot.
    api: String,
    /// `None` when the bot doesn't answer.
    backups: Option<Vec<Card>>,
    editor: Option<Editor>,
    import: Option<ImportedBackup>,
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

/// The backup being asked for.
#[derive(Serialize)]
struct Editor {
    form: NewBackup,
    has_messages: bool,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct Part {
    name: &'static str,
    label: String,
    is_held: bool,
}

pub async fn backups(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked, None).await
}

/// `POST /backups`: the bot reads the server on Discord and copies it.
pub async fn create_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        new: Some(String::new()),
        import: None,
    };
    let sent = request.form::<NewBackup>(NewBackup::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, &asked, Some(Sent::New(form))).await,
    };
    if let Err(refusal) = visit.send_to_bot(Method::POST, PATH, &form.body()).await {
        form.forms_mut().errors.push(refusal_texts::why(refusal));
        return show(&engine, &visit, request, &asked, Some(Sent::New(form))).await;
    }
    done(&engine, &visit, request, None).await
}

/// `POST /backups/import`: an exported copy, which the bot checks then keeps.
pub async fn import_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        new: None,
        import: Some(String::new()),
    };
    let sent = request.form::<ImportedBackup>(ImportedBackup::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            return show(&engine, &visit, request, &asked, Some(Sent::Import(form))).await;
        }
    };
    let path = format!("{PATH}/import");
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &form.body()).await {
        // The form stays as it is: the browser would forget the file it picked.
        let failure = Failure::refused(refusal.status, &refusal_texts::why(refusal));
        let page = format!("{}?import=1", link_to(visit.guild_id(), PATH));
        return Ok(refused(&request, failure, &page).await);
    }
    done(&engine, &visit, request, None).await
}

/// `POST /backups/{backup_id}/{change}`: `restore`, which the bot does, or
/// `delete`.
pub async fn change_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("backup_id").unwrap_or_default();
    let (changed, said) = match request.get_path("change") {
        Some("restore") => {
            let path = format!("{PATH}/{}/restore", urlencoding::encode(id));
            let answer = visit.send_to_bot(Method::POST, &path, &json!({})).await;
            let changed = answer
                .map(|_| ())
                .map_err(|refusal| Failure::refused(refusal.status, &refusal_texts::why(refusal)));
            (changed, Some(text("backups_restore_toast")))
        }
        Some("delete") => {
            let remove = backups::remove(
                visit.engine(),
                visit.member.clone(),
                path_with("backup_id", id)?,
            );
            let changed = read_long_answer_or_say::<Value>(remove)
                .await
                .map(|_| ())
                .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why));
            (changed, None)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(failure) = changed {
        let page = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &page).await);
    }
    done(&engine, &visit, request, said).await
}

/// The backups as they are then, with what there is to say.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Option<String>,
) -> Result<Response, Failure> {
    let address = link_to(visit.guild_id(), PATH);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(engine, visit, request, &Asked::default(), None).await?;
    let part = moved_to(part, &address);
    Ok(match said {
        Some(said) => saying(part, &said),
        None => part,
    })
}

/// The page, or its part for htmx. `sent`: what was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Option<Sent>,
) -> Result<Response, Failure> {
    let (shell, backups, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_long_answer::<Vec<Backup>>(backups::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let may_write = backups.is_some();
    let (sent_new, sent_import) = match sent {
        Some(Sent::New(form)) => (Some(form), None),
        Some(Sent::Import(form)) => (None, Some(form)),
        None => (None, None),
    };
    let import = (may_write && asked.import.is_some()).then(|| {
        sent_import.unwrap_or_else(|| request.form::<ImportedBackup>(ImportedBackup::NAME))
    });
    let editor = (may_write && asked.new.is_some()).then(|| {
        Editor::around(sent_new.unwrap_or_else(|| {
            let mut form = request.form::<NewBackup>(NewBackup::NAME);
            form.show_usual();
            form
        }))
    });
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
        import,
        editor,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "backups", &page))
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

impl Editor {
    fn around(form: NewBackup) -> Self {
        Self {
            has_messages: form.holds(MESSAGES),
            parts: PARTS
                .iter()
                .map(|(name, _, label)| Part {
                    name,
                    label: text(label),
                    is_held: form.holds(name),
                })
                .collect(),
            form,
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
