//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, DIALOG_PART, KEYS_PART, Made, PATH, Sent, TEMPLATE, address_of,
    assistants::{ASSISTANTS, Assistant, assistant, direct_link},
    editor::Editor,
    keys::{Key, Logs, ShownKey, ShownLog},
    server_tone::saved_tone,
    texts::TEXTS,
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use guild_mcp_keys::{
    self as mcp_keys,
    formulaires::{NewKey, ServerTone},
};
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::is_from_htmx,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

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
    /// The form of the tone: its name and its token.
    tone: ServerTone,
    tone_text: String,
    longest_tone: u32,
    editor: Option<Editor>,
    made: Option<Made>,
    assistants: Vec<Assistant>,
    gemini_example: String,
    logs: Option<Vec<ShownLog>>,
    text: &'static Texts,
}

/// The page, or for htmx the part it asks for: the dialog when one is opened,
/// else the keys.
pub(super) async fn show(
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
    let (zone, keys, logs, mut link, tone_text, shell) = tokio::join!(
        visit.timezone(engine),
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
        },
        // Without htmx, the link comes with the page.
        async {
            let key_id = asked.direct.as_deref()?;
            direct_link(engine, visit, &request.headers, key_id).await
        },
        async {
            if is_part {
                return String::new();
            }
            saved_tone(engine, visit).await
        },
        async {
            if is_part {
                return Ok(None);
            }
            page_frame::load(engine, &visit.member, PATH).await
        },
    );
    let zone = zone?;
    let keys = keys.flatten();
    let form = sent.refused.or_else(|| {
        (asked.new.is_some() && !is_made).then(|| {
            let mut form = request.form::<NewKey>(NewKey::NAME);
            form.show_usual();
            form
        })
    });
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
        tone: request.form(ServerTone::NAME),
        tone_text,
        longest_tone: ServerTone::LONGEST,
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
        text: kept_texts(TEXTS),
    };
    if is_part {
        let part = if has_dialog { DIALOG_PART } else { KEYS_PART };
        return Ok(render_page(request, part, None, "connection", &page));
    }
    let Some((shell, _)) = shell? else {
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
