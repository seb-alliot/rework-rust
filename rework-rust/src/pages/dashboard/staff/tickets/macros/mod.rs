//! The prepared answers of the support, what they do once sent, and the
//! signature of whoever reads the page.
pub mod articles;
mod bot_answers;
mod cards;
mod editor;

use std::collections::{BTreeMap, BTreeSet};

use runique::prelude::{
    serde_json::{self, Value, to_value},
    *,
};

use super::{PATH, Rights};
use articles::{Article, Articles};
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
pub struct Macros<'a> {
    /// The knowledge base in place of the prepared answers.
    articles: Option<Articles<'a>>,
    /// `(address, label, icon, whether it is shown)`.
    sections: [(String, String, &'static str, bool); 2],
    cards: Vec<Card<'a>>,
    categories: BTreeSet<&'a str>,
    new: String,
    editor: Option<Editor<'a>>,
    signature: Signature<'a>,
    /// Read by the previews.
    samples: String,
    steps: String,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Signature<'a> {
    content: &'a str,
    sends_as_me: bool,
    placeholder: String,
    /// Who it is sent as, by the preview.
    me: &'a str,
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

/// What the bot answered.
pub struct Answers {
    macros: Vec<Macro>,
    signature: SignatureAnswer,
    types: Vec<Choice>,
    roles: Vec<Choice>,
    /// Those of the knowledge base, when it is what is shown.
    articles: Option<Vec<Article>>,
}

impl Asked {
    fn shows_articles(&self) -> bool {
        self.section.as_deref() == Some("articles")
    }
}

/// What the script writes from, by name.
fn written(texts: BTreeMap<&str, String>) -> String {
    serde_json::to_string(&texts).unwrap_or_default()
}

/// What an answer does once sent, in words.
fn steps() -> String {
    let steps = [
        ("message", "tkm2_step_message"),
        ("retype", "tkm2_step_retype"),
        ("roles", "tkm2_step_roles"),
        ("survey", "tkm2_step_survey"),
        ("close", "tkm2_step_close"),
    ];
    let steps = steps.into_iter().map(|(name, label)| (name, text(label)));
    written(steps.collect())
}

impl Answers {
    /// `None` when the bot doesn't answer.
    pub async fn read(visit: &Visit, asked: &Asked) -> Option<Self> {
        let member = &visit.member;
        let (answer, signature, config, roles, articles) = tokio::join!(
            read_answer::<Answer>(tickets::setup::macros::read(visit.engine(), member.clone())),
            read_answer::<SignatureAnswer>(tickets::setup::signature::read(
                visit.engine(),
                member.clone()
            )),
            read_answer::<Config>(tickets::setup::settings::read(
                visit.engine(),
                member.clone()
            )),
            server_choices::roles(visit),
            async {
                if asked.shows_articles() {
                    articles::all(visit).await
                } else {
                    None
                }
            },
        );
        if asked.shows_articles() && articles.is_none() {
            return None;
        }
        Some(Self {
            macros: answer?.macros,
            signature: signature.unwrap_or_default(),
            types: config
                .map(|config| types_of(config.ticket_types))
                .unwrap_or_default(),
            roles: roles.unwrap_or_default(),
            articles,
        })
    }

    pub fn shown<'a>(
        &'a self,
        visit: &'a Visit,
        rights: &Rights,
        asked: &'a Asked,
        guild_name: &str,
    ) -> Macros<'a> {
        let (macros, id) = (&self.macros, visit.guild_id());
        let shows_articles = asked.shows_articles();
        let tab = link_to(id, &format!("{PATH}/macros"));
        let categories = macros.iter().filter_map(|each| each.category.as_deref());
        let most = macros.iter().map(|each| each.usage_count).max();
        let most = most.unwrap_or_default().max(1) as f64;
        let edited = asked.edited.as_deref().and_then(|edited| {
            let opened = macros.iter().find(|each| each.id == edited);
            (edited == "new" || opened.is_some()).then_some(opened)
        });
        let sections = [
            (tab.clone(), text("kbl_seg_macros"), "zap", !shows_articles),
            (
                format!("{tab}?section=articles"),
                text("kbl_seg_articles"),
                "file-text",
                shows_articles,
            ),
        ];
        Macros {
            articles: self.articles.as_deref().map(|articles| {
                let edited = asked.article.as_deref();
                Articles::of(articles, id, edited, &self.types, rights.deletes)
            }),
            sections,
            cards: macros
                .iter()
                .map(|each| Card::of(each, &tab, most, rights.deletes))
                .collect(),
            categories: categories.filter(|name| !name.is_empty()).collect(),
            new: format!("{tab}?macro=new"),
            emojis: Emojis::of(id),
            editor: edited.map(|opened| Editor::of(opened, &tab, &self.types, &self.roles)),
            signature: Signature {
                content: &self.signature.content,
                sends_as_me: self.signature.send_as_me,
                placeholder: text_with(
                    "bot_ticket_signature_placeholder",
                    &[("staff", "{staff}"), ("server", "{server}")],
                ),
                me: &visit.member.session.username,
            },
            samples: self.samples(&visit.member.session.username, guild_name),
            steps: steps(),
        }
    }

    /// What the previews put in place of the variables.
    fn samples(&self, me: &str, guild_name: &str) -> String {
        let sample = |name: &str| match name {
            "user" => format!("@{}", text("mb_member_fallback")),
            "staff" => format!("@{me}"),
            "ticket_id" => "a1b2c3".to_string(),
            "ticket_channel" | "ticket_link" => "#ticket-a1b2c3".to_string(),
            "ticket_type" => self
                .types
                .first()
                .map_or_else(|| "Support".to_string(), |kind| kind.name.clone()),
            _ => guild_name.to_string(),
        };
        written(VARIABLES.map(|name| (name, sample(name))).into())
    }
}

/// The kinds of tickets of the settings, which the bot keeps as it got them.
pub fn types_of(saved: Value) -> Vec<Choice> {
    let Value::Array(kinds) = saved else {
        return Vec::new();
    };
    let kinds = kinds.into_iter().filter_map(|mut kind| {
        let mut taken = |name: &str| match kind.get_mut(name)?.take() {
            Value::String(own) => Some(own),
            _ => None,
        };
        Some(Choice {
            id: taken("id")?,
            name: taken("label")?,
        })
    });
    kinds.collect()
}
