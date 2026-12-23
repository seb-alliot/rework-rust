//! `/dashboard/{guild_id}/mcp-settings`, as `MCPSettings.svelte`: the keys an AI
//! assistant reads and acts on this server with, how to plug each assistant in,
//! the REST address, the widget to embed, and what the MCP server last saw
//! (`?logs=1`).
mod texts;

use chrono::{DateTime, Utc};
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

use crate::common::response::Failure;
use crate::guild::mcp_keys;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        translated_texts::{Texts, day_and_time, text, text_with, texts},
    },
};
use crate::settings::SETTINGS;

const TEMPLATE: &str = "pages/dashboard/configuration/ai_connection.html";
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
/// Ticked when the form opens.
const USUAL: [&str; 3] = ["READ_STATS", "READ_MEMBERS", "READ_SANCTIONS"];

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

// ── What the bot answers ────────────────────────────────────────────────────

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

// ── What the page shows ─────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct Asked {
    logs: Option<String>,
}

/// What `pages/dashboard/configuration/ai_connection.html` shows.
#[derive(Serialize)]
struct ConnectionPage {
    api: String,
    here: String,
    endpoint: String,
    rest: String,
    /// The widget's address without its `type` and `theme`, which the script adds.
    widget: String,
    /// The bot didn't answer, or refused.
    is_missing: bool,
    keys: Vec<ShownKey>,
    sections: Vec<Section>,
    presets: Vec<Preset>,
    assistants: Vec<Assistant>,
    gemini_example: String,
    logs: Option<Vec<ShownLog>>,
    /// `{selected}` and `{total}`, `{read}` and `{write}` left to the script.
    count: String,
    summary: String,
    text: Texts,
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
    delete_url: String,
    direct_url: String,
}

#[derive(Serialize, Clone)]
struct Permission {
    value: String,
    label: String,
    description: String,
    /// The description in the form, without its leading `⚠`.
    hint: String,
    is_write: bool,
    is_usual: bool,
}

#[derive(Serialize)]
struct Section {
    id: &'static str,
    title: String,
    hint: String,
    icon: &'static str,
    is_write: bool,
    permissions: Vec<Permission>,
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
        is_usual: USUAL.contains(&value),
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
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, _state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let zone = visit.timezone(&engine).await?;
    let api = format!("/api/dashboard/guilds/{id}");
    let wants_logs = asked.logs.is_some();
    let (keys, logs) = tokio::join!(
        read_answer::<Vec<Key>>(mcp_keys::read(visit.engine(), visit.member.clone())),
        async {
            if wants_logs {
                visit.ask_bot::<Logs>("/mcp-logs").await
            } else {
                None
            }
        }
    );
    let endpoint = format!("{}/api/mcp/{id}", SETTINGS.dashboard_url);

    let all: Vec<Permission> = PERMISSIONS
        .iter()
        .map(|(value, _)| permission(value))
        .collect();
    let (reads, writes): (Vec<Permission>, Vec<Permission>) =
        all.iter().cloned().partition(|each| !each.is_write);
    let joined = |list: &[Permission]| {
        list.iter()
            .map(|each| each.value.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };

    let page = ConnectionPage {
        here: format!("/dashboard/{id}{PATH}"),
        rest: format!("{}/api/v1/{id}", SETTINGS.dashboard_url),
        widget: format!("{}/api/public/widgets/{id}/embed", SETTINGS.dashboard_url),
        is_missing: keys.is_none(),
        keys: keys
            .unwrap_or_default()
            .into_iter()
            .map(|key| ShownKey {
                is_orphan: key.owner_id.as_deref().is_none_or(str::is_empty),
                last_used: text_with(
                    "mcp_last_used",
                    &[(
                        "date",
                        &key.last_used_at
                            .map_or_else(|| "-".to_string(), |date| day_and_time(&date, &zone)),
                    )],
                ),
                permissions: key
                    .permissions
                    .iter()
                    .map(|each| permission(each))
                    .collect(),
                delete_confirm: format!(
                    "{}\n\n{}",
                    text("mcp_delete_modal_title"),
                    text_with("mcp_delete_modal_desc", &[("name", &key.name)])
                ),
                delete_url: format!("{api}/mcp-keys/{}", key.id),
                direct_url: format!("{api}/mcp-keys/{}/direct-url", key.id),
                id: key.id,
                name: key.name,
                display_key: key.display_key,
            })
            .collect(),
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
                ticks: joined(&all),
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
                id: "read",
                title: text("mcp_perm_read_section"),
                hint: text("mcp_perm_read_section_hint"),
                icon: "eye",
                is_write: false,
                permissions: reads,
            },
            Section {
                id: "write",
                title: text("mcp_perm_write_section"),
                hint: text("mcp_perm_write_section_hint"),
                icon: "edit-3",
                is_write: true,
                permissions: writes,
            },
        ],
        assistants: ASSISTANTS.into_iter().map(assistant).collect(),
        gemini_example: format!(
            "{{\n  \"type\": \"mcp_server\",\n  \"name\": \"Kotbo\",\n  \"url\": \"{endpoint}\",\n  \"headers\": {{\n    \"Authorization\": \"Bearer mcp_...\"\n  }}\n}}"
        ),
        logs: wants_logs.then(|| {
            logs.unwrap_or_default()
                .logs
                .into_iter()
                .map(|log| ShownLog {
                    time: log
                        .ts
                        .map(|ts| ts.with_timezone(&zone).format("%H:%M:%S").to_string())
                        .unwrap_or_default(),
                    level: match log.level.as_str() {
                        "error" | "warn" => log.level.clone(),
                        _ => "info".into(),
                    },
                    request: format!("{} {}", log.method, log.url),
                    agent: if log.ua.is_empty() {
                        text("mcp_logs_no_ua")
                    } else {
                        log.ua
                    },
                    data: serde_json::to_string_pretty(&log.data).unwrap_or_default(),
                    id: log.id,
                    event: log.event,
                })
                .collect()
        }),
        count: text_with(
            "mcp_perm_count",
            &[("selected", "{selected}"), ("total", "{total}")],
        ),
        summary: text_with("mcp_summary", &[("read", "{read}"), ("write", "{write}")]),
        endpoint,
        api,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "connection", &page).await)
}
