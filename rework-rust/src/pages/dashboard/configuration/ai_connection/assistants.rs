//! How to plug each assistant in.
use runique::prelude::*;

use super::{DirectAnswer, MadeLink, keys::color_of};
use dashboard_frame::visit::member_visit::Visit;
use guild_mcp_keys as mcp_keys;
use tools::{
    answers::route_answers::{path_with, read_long_answer},
    writing::translated_texts::{Texts, day, text, text_with},
};

/// The assistants, each with where it is set and its documentation.
pub(super) const ASSISTANTS: [(&str, &str, &str, &str); 4] = [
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

/// What `_ai_connection_direct_link.html` shows.
#[derive(Serialize)]
pub(super) struct DirectLink {
    pub(super) link: MadeLink,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Assistant {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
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

pub(super) fn assistant(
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

/// An address that opens the server with the key `key_id` by itself; `None` when
/// it can't be made.
pub(super) async fn direct_link(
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
