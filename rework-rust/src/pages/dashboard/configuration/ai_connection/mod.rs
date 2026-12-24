//! `/dashboard/{guild_id}/mcp-settings`, as `MCPSettings.svelte`: the keys an AI
//! assistant reads and acts on this server with, how to plug each assistant in,
//! the REST address, the widget to embed, and what the MCP server last saw
//! (`?logs=1`). The dialogs are in the address too: `?new=1`.
mod texts;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value},
        *,
    },
    success,
};

use crate::common::{request::JsonBody, response::Failure};
use crate::formulaires::mcp_keys::NewKey;
use crate::guild::{access::Own, mcp_keys};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{check_action, is_from_htmx, refused, saved},
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        route_answers::{path_with, read_answer, read_long_answer, read_long_answer_or_say},
        translated_texts::{Texts, day, day_and_time, text, text_with, texts},
    },
};
use crate::settings::SETTINGS;

const TEMPLATE: &str = "pages/dashboard/configuration/ai_connection.html";
/// What htmx swaps: the keys, the dialog that is open, and the link of a key.
const KEYS_PART: &str = "pages/dashboard/configuration/_ai_connection_keys.html";
const DIALOG_PART: &str = "pages/dashboard/configuration/_ai_connection_dialog.html";
const DIRECT_PART: &str = "pages/dashboard/configuration/_ai_connection_direct_link.html";
const PATH: &str = "/mcp-settings";

/// What a key may read or do, in the order Svelte lists them.
const PERMISSIONS: [(&str, &str); 18] = [
    ("READ_STATS", "read_stats"),
    ("READ_MEMBERS", "read_members"),
    ("READ_SANCTIONS", "read_sanctions"),
    ("READ_STAFF", "read_staff"),
    ("READ_TICKETS", "read_tickets"),
    ("READ_COMMUNITY", "read_community"),
    ("READ_ECONOMY", "read_economy"),
    ("READ_MODERATION", "read_moderation"),
    ("READ_ANALYTICS", "read_analytics"),
    ("WRITE_SANCTIONS", "write_sanctions"),
    ("WRITE_MESSAGES", "write_messages"),
    ("WRITE_TICKETS", "write_tickets"),
    ("WRITE_COMMUNITY", "write_community"),
    ("WRITE_MEMBERS", "write_members"),
    ("READ_WORKFLOWS", "read_workflows"),
    ("WRITE_WORKFLOWS", "write_workflows"),
    ("READ_SITE", "read_site"),
    ("WRITE_SITE", "write_site"),
];

/// The assistants, each with where it is set and its documentation.
const ASSISTANTS: [(&str, &str, &str, &str); 4] = [
    (
        "claude",
        "Claude",
        "https://claude.ai/settings/connectors",
        "https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp",
    ),
    (
        "chatgpt",
        "ChatGPT",
        "https://chatgpt.com/#settings/Apps",
        "https://developers.openai.com/api/docs/guides/developer-mode",
    ),
    (
        "gemini",
        "Gemini",
        "https://ai.google.dev/gemini-api/docs/interactions/deep-research",
        "https://ai.google.dev/gemini-api/docs/interactions/deep-research",
    ),
    (
        "mammouth",
        "Mammouth",
        "https://mammouth.ai/",
        "https://mammouth.ai/",
    ),
];

/// The colours of `localInitialAvatar`, dark enough under white text.
const INITIAL_COLORS: [&str; 10] = [
    "#7c3aed", "#2563eb", "#0891b2", "#059669", "#ca8a04", "#ea580c", "#dc2626", "#db2777",
    "#4f46e5", "#475569",
];

// ── What the routes and the bot answer ────────────────────────────────────────────────────

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Key {
    id: String,
    name: String,
    display_key: String,
    permissions: Vec<String>,
    last_used_at: Option<DateTime<Utc>>,
    owner_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Logs {
    logs: Vec<LogEntry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LogEntry {
    id: String,
    ts: Option<DateTime<Utc>>,
    level: String,
    event: String,
    method: String,
    url: String,
    ua: String,
    data: Value,
}

/// A key just made: `secret` is never given again.
#[derive(Deserialize, Serialize)]
struct Made {
    id: String,
    #[serde(rename(deserialize = "fullKey"))]
    secret: String,
    #[serde(skip_deserializing)]
    direct_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DirectAnswer {
    direct_url: String,
    expires_at: DateTime<Utc>,
}

/// What became of the form of a new key.
#[derive(Default)]
struct Sent {
    refused: Option<NewKey>,
    made: Option<Made>,
}

// ── What the page shows ─────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
pub struct Asked {
    logs: Option<String>,
    new: Option<String>,
    /// The key to make a direct link of.
    direct: Option<String>,
}

/// What `pages/dashboard/configuration/ai_connection.html` shows.
#[derive(Serialize)]
struct ConnectionPage {
    address: String,
    endpoint: String,
    rest: String,
    /// The widget's address without its `type` and `theme`, which the script adds.
    widget: String,
    /// The keys come with the dialog, and go in their own place.
    is_beside: bool,
    /// The route didn't answer, or refused.
    is_missing: bool,
    keys: Vec<ShownKey>,
    editor: Option<Editor>,
    made: Option<Made>,
    assistants: Vec<Assistant>,
    gemini_example: String,
    logs: Option<Vec<ShownLog>>,
    text: Texts,
}

/// The key being asked for.
#[derive(Serialize)]
struct Editor {
    form: NewKey,
    permissions_error: Option<String>,
    sections: Vec<Section>,
    presets: Vec<Preset>,
    /// `{selected}` and `{total}`, `{read}` and `{write}` left to the script.
    count: String,
    summary: String,
}

/// What `_ai_connection_direct_link.html` shows.
#[derive(Serialize)]
struct DirectLink {
    link: MadeLink,
    text: Texts,
}

#[derive(Serialize)]
struct MadeLink {
    url: String,
    expires: String,
}

#[derive(Serialize)]
struct ShownKey {
    id: String,
    name: String,
    display_key: String,
    is_orphan: bool,
    last_used: String,
    permissions: Vec<Permission>,
    delete_confirm: String,
    /// The direct link just asked for.
    link: Option<MadeLink>,
}

#[derive(Serialize)]
struct Permission {
    value: String,
    label: String,
    description: String,
    /// The description in the form, without its leading `⚠`.
    hint: String,
    is_write: bool,
}

#[derive(Serialize)]
struct Choice {
    permission: Permission,
    is_ticked: bool,
}

#[derive(Serialize)]
struct Section {
    title: String,
    hint: String,
    icon: &'static str,
    is_write: bool,
    choices: Vec<Choice>,
}

#[derive(Serialize)]
struct Preset {
    label: String,
    hint: String,
    icon: &'static str,
    /// The permissions it ticks, separated by spaces.
    ticks: String,
}

#[derive(Serialize)]
struct Assistant {
    id: &'static str,
    name: &'static str,
    initial: String,
    color: &'static str,
    badge: String,
    setup_url: &'static str,
    docs_url: &'static str,
    action: String,
    note: String,
    tutorial: String,
    fields: Vec<Field>,
    steps: Vec<String>,
}

#[derive(Serialize)]
struct Field {
    label: &'static str,
    value: String,
}

#[derive(Serialize)]
struct ShownLog {
    id: String,
    time: String,
    level: String,
    event: String,
    request: String,
    agent: String,
    data: String,
}

fn permission(value: &str) -> Permission {
    let key = PERMISSIONS
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, key)| *key);
    let description: String = key
        .map(|key| text(&format!("mcp_perm_{key}_desc")))
        .unwrap_or_default();
    Permission {
        value: value.to_string(),
        hint: description.trim_start_matches('⚠').trim_start().to_string(),
        description,
        label: key.map_or_else(
            || value.to_string(),
            |key| text(&format!("mcp_perm_{key}_label")),
        ),
        is_write: value.starts_with("WRITE_"),
    }
}

/// FNV-1a over the UTF-16 units, as `seedHash`: the same name, the same colour.
fn color_of(name: &str) -> &'static str {
    let hash = name.encode_utf16().fold(0x811c_9dc5_u32, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    });
    INITIAL_COLORS[hash as usize % INITIAL_COLORS.len()]
}

fn assistant(
    (id, name, setup_url, docs_url): (&'static str, &'static str, &'static str, &'static str),
) -> Assistant {
    let key = |what: &str| format!("mcp_help_{id}_{what}");
    let fields = match id {
        "claude" => vec![
            ("Name", "Kotbo".to_string()),
            ("URL", text(&key("field_url"))),
            ("Advanced settings", text(&key("field_advanced"))),
        ],
        "chatgpt" => vec![
            ("App name", "Kotbo".to_string()),
            ("MCP server URL", text(&key("field_url"))),
            ("Authentication", text(&key("field_auth"))),
        ],
        "gemini" => vec![
            ("type", "mcp_server".to_string()),
            ("name", "Kotbo".to_string()),
            ("url", text(&key("field_url"))),
            ("headers", text(&key("field_headers"))),
        ],
        _ => vec![
            ("Name", "Kotbo".to_string()),
            ("MCP server URL", text(&key("field_url"))),
            ("Authentication", text(&key("field_auth"))),
        ],
    };
    Assistant {
        id,
        name,
        initial: name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        color: color_of(name),
        badge: text(&format!("mcp_help_guide_{id}_badge")),
        setup_url,
        docs_url,
        action: text(&key("action")),
        note: text(&key("note")),
        tutorial: text_with("mcp_help_tutorial_title", &[("name", name)]),
        fields: fields
            .into_iter()
            .map(|(label, value)| Field { label, value })
            .collect(),
        steps: (1..=5)
            .map(|step| text(&key(&format!("step{step}"))))
            .collect(),
    }
}

pub async fn mcp_settings(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let direct = asked.direct.as_deref();
    let Some(key_id) = direct.filter(|_| is_from_htmx(&request.headers)) else {
        return show(&engine, &visit, request, &asked, Sent::default()).await;
    };
    let link = direct_link(&engine, &visit, &request.headers, key_id).await;
    let Some(link) = link else {
        let why = text("mcp_toast_err_direct_url");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let key = DirectLink {
        link,
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, DIRECT_PART, None, "direct", &key))
}

/// `POST /mcp-settings`: the key is shown once, in the answer.
pub async fn make_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    if let Err(failure) = mcp_keys::may_make(&engine.db, &visit.member).await {
        return Ok(refused(&request, failure, &address_of(&visit)).await);
    }
    let asked = Asked {
        new: Some(String::new()),
        ..Asked::default()
    };
    let sent = request.form::<NewKey>(NewKey::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let sent = Sent {
                refused: Some(form),
                made: None,
            };
            return show(&engine, &visit, request, &asked, sent).await;
        }
    };
    let made = read_long_answer_or_say::<Made>(mcp_keys::create(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(form.body()),
    ))
    .await;
    let sent = match made {
        Ok(mut made) => {
            made.direct_url = direct_link(&engine, &visit, &request.headers, &made.id)
                .await
                .map(|link| link.url);
            Sent {
                made: Some(made),
                refused: None,
            }
        }
        Err(why) => {
            form.forms_mut().errors.push(why);
            Sent {
                refused: Some(form),
                made: None,
            }
        }
    };
    show(&engine, &visit, request, &asked, sent).await
}

/// `POST /mcp-settings/keys/{key_id}/delete`.
pub async fn delete_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let address = address_of(&visit);
    let id = request.get_path("key_id").unwrap_or_default();
    let removed = read_long_answer_or_say::<Value>(mcp_keys::turn_off(
        visit.engine(),
        Own(visit.member.clone()),
        path_with("key_id", id)?,
    ))
    .await;
    if let Err(why) = removed {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return Ok(refused(&request, failure, &address).await);
    }
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("mcp_toast_key_revoked"));
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(&engine, &visit, request, &Asked::default(), Sent::default()).await?;
    Ok(saved(part))
}

fn address_of(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

/// An address that opens the server with the key `key_id` by itself; `None` when
/// it can't be made.
async fn direct_link(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
    key_id: &str,
) -> Option<MadeLink> {
    let answer: DirectAnswer = read_long_answer(mcp_keys::read_direct_link(
        visit.engine(),
        visit.member.clone(),
        path_with("key_id", key_id).ok()?,
        headers.clone(),
    ))
    .await?;
    let zone = visit.timezone(engine).await.ok()?;
    let date = day(&answer.expires_at, &zone);
    Some(MadeLink {
        url: answer.direct_url,
        expires: text_with("mcp_direct_url_expires", &[("date", &date)]),
    })
}

/// The page, or for htmx the part it asks for: the dialog when one is opened,
/// else the keys.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Sent,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    let has_dialog = asked.new.is_some() || asked.logs.is_some();
    let is_made = sent.made.is_some();
    let id = visit.guild_id();
    let zone = visit.timezone(engine).await?;
    let (keys, logs) = tokio::join!(
        async {
            if is_part && has_dialog && !is_made {
                return None;
            }
            let keys = mcp_keys::read(visit.engine(), visit.member.clone());
            Some(read_answer::<Vec<Key>>(keys).await)
        },
        async {
            asked.logs.as_ref()?;
            let logs = visit.ask_bot::<Logs>("/mcp-logs").await;
            Some(logs.unwrap_or_default())
        }
    );
    let keys = keys.flatten();
    let form = sent.refused.or_else(|| {
        (asked.new.is_some() && !is_made).then(|| {
            let mut form = request.form::<NewKey>(NewKey::NAME);
            form.show_usual();
            form
        })
    });
    // Without htmx, the link comes with the page.
    let mut link = match asked.direct.as_deref() {
        Some(key_id) => direct_link(engine, visit, &request.headers, key_id).await,
        None => None,
    };
    let endpoint = format!("{}/api/mcp/{id}", SETTINGS.dashboard_url);
    let page = ConnectionPage {
        address: address_of(visit),
        rest: format!("{}/api/v1/{id}", SETTINGS.dashboard_url),
        widget: format!("{}/api/public/widgets/{id}/embed", SETTINGS.dashboard_url),
        is_beside: is_part && is_made,
        is_missing: keys.is_none(),
        keys: keys
            .unwrap_or_default()
            .into_iter()
            .map(|key| {
                let is_asked = asked.direct.as_deref() == Some(key.id.as_str());
                let link = if is_asked { link.take() } else { None };
                key.shown(link, &zone)
            })
            .collect(),
        editor: form.map(Editor::around),
        made: sent.made,
        assistants: if is_part {
            Vec::new()
        } else {
            ASSISTANTS.into_iter().map(assistant).collect()
        },
        gemini_example: format!(
            "{{\n  \"type\": \"mcp_server\",\n  \"name\": \"Kotbo\",\n  \"url\": \"{endpoint}\",\n  \"headers\": {{\n    \"Authorization\": \"Bearer mcp_...\"\n  }}\n}}"
        ),
        logs: logs.map(|answer| {
            answer
                .logs
                .into_iter()
                .map(|log| log.shown(&zone))
                .collect()
        }),
        endpoint,
        text: texts(texts::TEXTS),
    };
    if is_part {
        let part = if has_dialog { DIALOG_PART } else { KEYS_PART };
        return Ok(render_page(request, part, None, "connection", &page));
    }
    let Some((shell, _)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "connection",
        &page,
    ))
}

impl Key {
    fn shown(self, link: Option<MadeLink>, zone: &Tz) -> ShownKey {
        let last_used = self
            .last_used_at
            .map_or_else(|| "-".to_string(), |date| day_and_time(&date, zone));
        ShownKey {
            is_orphan: self.owner_id.as_deref().is_none_or(str::is_empty),
            last_used: text_with("mcp_last_used", &[("date", &last_used)]),
            permissions: self
                .permissions
                .iter()
                .map(|each| permission(each))
                .collect(),
            delete_confirm: format!(
                "{}\n\n{}",
                text("mcp_delete_modal_title"),
                text_with("mcp_delete_modal_desc", &[("name", &self.name)])
            ),
            link,
            id: self.id,
            name: self.name,
            display_key: self.display_key,
        }
    }
}

impl LogEntry {
    fn shown(self, zone: &Tz) -> ShownLog {
        ShownLog {
            time: self
                .ts
                .map(|ts| ts.with_timezone(zone).format("%H:%M:%S").to_string())
                .unwrap_or_default(),
            level: match self.level.as_str() {
                "error" | "warn" => self.level.clone(),
                _ => "info".into(),
            },
            request: format!("{} {}", self.method, self.url),
            agent: if self.ua.is_empty() {
                text("mcp_logs_no_ua")
            } else {
                self.ua
            },
            data: serde_json::to_string_pretty(&self.data).unwrap_or_default(),
            id: self.id,
            event: self.event,
        }
    }
}

impl Editor {
    fn around(form: NewKey) -> Self {
        let ticked = form.permissions();
        let all: Vec<Choice> = PERMISSIONS
            .iter()
            .map(|(value, _)| Choice {
                is_ticked: ticked.contains(value),
                permission: permission(value),
            })
            .collect();
        let joined = |list: &[Choice]| {
            list.iter()
                .map(|each| each.permission.value.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let every = joined(&all);
        let (reads, writes): (Vec<Choice>, Vec<Choice>) =
            all.into_iter().partition(|each| !each.permission.is_write);
        Self {
            permissions_error: form.forms().errors().remove("permissions"),
            presets: vec![
                Preset {
                    label: text("mcp_preset_read_only"),
                    hint: text("mcp_preset_read_only_hint"),
                    icon: "eye",
                    ticks: joined(&reads),
                },
                Preset {
                    label: text("mcp_preset_all"),
                    hint: text("mcp_preset_all_hint"),
                    icon: "zap",
                    ticks: every,
                },
                Preset {
                    label: text("mcp_preset_none"),
                    hint: text("mcp_preset_none_hint"),
                    icon: "rotate-ccw",
                    ticks: String::new(),
                },
            ],
            sections: vec![
                Section {
                    title: text("mcp_perm_read_section"),
                    hint: text("mcp_perm_read_section_hint"),
                    icon: "eye",
                    is_write: false,
                    choices: reads,
                },
                Section {
                    title: text("mcp_perm_write_section"),
                    hint: text("mcp_perm_write_section_hint"),
                    icon: "edit-3",
                    is_write: true,
                    choices: writes,
                },
            ],
            count: text_with(
                "mcp_perm_count",
                &[("selected", "{selected}"), ("total", "{total}")],
            ),
            summary: text_with("mcp_summary", &[("read", "{read}"), ("write", "{write}")]),
            form,
        }
    }
}
