//! The prepared answers of the support, what they do once sent, and the
//! signature of whoever reads the page.
pub mod articles;
mod bot_answers;
mod cards;
mod editor;

use runique::prelude::{
    serde_json::{self, Value, json, to_value},
    *,
};

use super::{PATH, Rights};
use articles::Articles;
use bot_answers::{Answer, Config, Macro, SignatureAnswer};
use cards::Card;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use editor::{Editor, LONGEST_NAME, VARIABLES};
use guild_tickets as tickets;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The macro edited, `new` for one more.
    #[serde(rename = "macro")]
    edited: Option<String>,
    /// `articles`; the prepared answers otherwise.
    section: Option<String>,
    /// The article edited, `new` for one more.
    article: Option<String>,
}

/// As `components/tickets/macros.html` takes it.
#[derive(Serialize)]
pub struct Macros {
    /// The knowledge base in place of the prepared answers.
    articles: Option<Articles>,
    /// `(address, label, icon, whether it is shown)`.
    sections: [(String, String, &'static str, bool); 2],
    cards: Vec<Card>,
    categories: Vec<String>,
    new: String,
    editor: Option<Editor>,
    signature: Signature,
    /// Read by the previews.
    samples: String,
    steps: String,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Signature {
    content: String,
    sends_as_me: bool,
    placeholder: String,
    /// Who it is sent as, by the preview.
    me: String,
}

/// The macro `macro_id` as its route reads it, turned on or off. The route takes it whole.
pub async fn switched(visit: &Visit, macro_id: &str, is_on: bool) -> Option<Value> {
    let mut each = read_one(visit, macro_id).await?;
    each.enabled = is_on;
    to_value(each).ok()
}

/// The same under a name that says it is a copy.
pub async fn copied(visit: &Visit, macro_id: &str) -> Option<Value> {
    let mut each = read_one(visit, macro_id).await?;
    let name = text_with("tkm2_copy_name", &[("name", &each.name)]);
    each.name = name.chars().take(LONGEST_NAME).collect();
    to_value(each).ok()
}

async fn read_one(visit: &Visit, macro_id: &str) -> Option<Macro> {
    let all = tickets::setup::macros::read(visit.engine(), visit.member.clone());
    let macros = read_answer::<Answer>(all).await?.macros;
    macros.into_iter().find(|each| each.id == macro_id)
}

/// `None` when the bot doesn't answer.
pub async fn load(
    visit: &Visit,
    rights: &Rights,
    asked: Asked,
    guild_name: &str,
) -> Option<Macros> {
    let (answer, signature, config, roles) = tokio::join!(
        read_answer::<Answer>(tickets::setup::macros::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<SignatureAnswer>(tickets::setup::signature::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Config>(tickets::setup::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        server_choices::roles(visit),
    );
    let macros = answer?.macros;
    let signature = signature.unwrap_or_default();
    let types = config
        .map(|config| types_of(&config.ticket_types))
        .unwrap_or_default();
    let id = visit.guild_id();
    let shows_articles = asked.section.as_deref() == Some("articles");
    let articles = if shows_articles {
        Some(
            articles::load(
                visit,
                asked.article.as_deref(),
                types.clone(),
                rights.deletes,
            )
            .await?,
        )
    } else {
        None
    };
    let tab = link_to(id, &format!("{PATH}/macros"));
    let me = &visit.member.session.username;
    let mut categories: Vec<String> = macros
        .iter()
        .filter_map(|each| each.category.clone().filter(|name| !name.is_empty()))
        .collect();
    categories.sort();
    categories.dedup();
    let most = macros.iter().map(|each| each.usage_count).max();
    let most = most.unwrap_or_default().max(1) as f64;
    let editor = asked.edited.as_deref().and_then(|edited| {
        let opened = macros.iter().find(|each| each.id == edited);
        (edited == "new" || opened.is_some()).then(|| {
            Editor::of(
                opened,
                &tab,
                types.clone(),
                roles.clone().unwrap_or_default(),
            )
        })
    });
    let sample = |name: &str| match name {
        "user" => format!("@{}", text("mb_member_fallback")),
        "staff" => format!("@{me}"),
        "ticket_id" => "a1b2c3".to_string(),
        "ticket_channel" | "ticket_link" => "#ticket-a1b2c3".to_string(),
        "ticket_type" => types
            .first()
            .map_or_else(|| "Support".to_string(), |kind| kind.name.clone()),
        _ => guild_name.to_string(),
    };
    let samples: serde_json::Map<String, serde_json::Value> = VARIABLES
        .iter()
        .map(|name| (String::from(*name), serde_json::Value::from(sample(name))))
        .collect();
    Some(Macros {
        articles,
        sections: [
            (tab.clone(), text("kbl_seg_macros"), "zap", !shows_articles),
            (
                format!("{tab}?section=articles"),
                text("kbl_seg_articles"),
                "file-text",
                shows_articles,
            ),
        ],
        cards: macros
            .iter()
            .map(|each| Card::of(each, &tab, most, rights.deletes))
            .collect(),
        categories,
        new: format!("{tab}?macro=new"),
        emojis: Emojis::of(id),
        editor,
        signature: Signature {
            content: signature.content,
            sends_as_me: signature.send_as_me,
            placeholder: text_with(
                "bot_ticket_signature_placeholder",
                &[("staff", "{staff}"), ("server", "{server}")],
            ),
            me: me.clone(),
        },
        samples: serde_json::Value::Object(samples).to_string(),
        steps: json!({
            "message": text("tkm2_step_message"),
            "retype": text("tkm2_step_retype"),
            "roles": text("tkm2_step_roles"),
            "survey": text("tkm2_step_survey"),
            "close": text("tkm2_step_close"),
        })
        .to_string(),
    })
}

/// The kinds of tickets of the settings, which the bot keeps as it got them.
pub fn types_of(saved: &serde_json::Value) -> Vec<Choice> {
    let kinds = saved.as_array().map(Vec::as_slice).unwrap_or_default();
    kinds
        .iter()
        .filter_map(|kind| {
            Some(Choice {
                id: kind.get("id")?.as_str()?.to_string(),
                name: kind.get("label")?.as_str()?.to_string(),
            })
        })
        .collect()
}
