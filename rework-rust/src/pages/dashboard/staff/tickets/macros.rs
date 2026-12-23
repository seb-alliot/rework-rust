//! The prepared answers of the support, what they do once sent, and the
//! signature of whoever reads the page.
use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use super::{PATH, Rights};
use crate::guild::tickets;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    emojis::Emojis,
    form_choices::{self, Choice},
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{number, text, text_with},
};

/// A Discord message: longer, it wouldn't be sent.
const LONGEST: u32 = 2000;
const LONGEST_NAME: usize = 100;
const VARIABLES: [&str; 7] = [
    "user",
    "staff",
    "ticket_id",
    "ticket_channel",
    "ticket_link",
    "ticket_type",
    "server",
];
/// The colors a category may take, always the same for a name.
const CATEGORY_TONES: [&str; 6] = ["primary", "sky", "purple", "warning", "success", "error"];

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The macro edited, `new` for one more.
    #[serde(rename = "macro")]
    edited: Option<String>,
}

/// `/tickets/macros`.
#[derive(Deserialize)]
struct Answer {
    macros: Vec<Macro>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Macro {
    #[serde(skip_serializing)]
    id: String,
    name: String,
    category: Option<String>,
    emoji: Option<String>,
    content: String,
    enabled: bool,
    position: i64,
    #[serde(default)]
    ticket_type_ids: Vec<String>,
    #[serde(default)]
    allowed_role_ids: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    auto_send_on_open: bool,
    set_ticket_type_id: Option<String>,
    add_role_id: Option<String>,
    remove_role_id: Option<String>,
    request_satisfaction: bool,
    close_ticket: bool,
    #[serde(skip_serializing)]
    usage_count: i64,
}

/// `/tickets/signature`: that of who reads the page.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureAnswer {
    content: String,
    send_as_me: bool,
}

/// `/tickets/config`, of which only the kinds of tickets.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    ticket_types: serde_json::Value,
}

/// As `components/tickets/macros.html` takes it.
#[derive(Serialize)]
pub struct Macros {
    server: String,
    cards: Vec<Card>,
    categories: Vec<String>,
    new: String,
    editor: Option<Editor>,
    signature: Signature,
    /// Read by the previews.
    samples: String,
    steps: String,
    emojis: Option<Emojis>,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    emoji: Option<Vec<Piece>>,
    category: Option<String>,
    tone: &'static str,
    /// What the search looks in.
    words: String,
    is_auto: bool,
    enabled: bool,
    /// The whole macro, `enabled` turned over: the bot checks it all again.
    switched: String,
    switch_label: String,
    content: String,
    chips: Vec<String>,
    uses: String,
    /// Against the most used one, out of 100.
    bar: f64,
    edit: String,
    copy: String,
    /// For who deletes.
    deletion: Option<String>,
}

#[derive(Serialize)]
struct Editor {
    title: String,
    writes: String,
    /// Once saved.
    says: String,
    closes_to: String,
    name: String,
    category: String,
    emoji: String,
    content: String,
    longest: u32,
    count: String,
    placeholder: String,
    marks: Vec<Mark>,
    types: Vec<Choice>,
    picked_types: Vec<String>,
    roles: Vec<Choice>,
    picked_roles: Vec<String>,
    keywords: String,
    retype: String,
    adds_role: String,
    removes_role: String,
    asks_rating: bool,
    closes: bool,
    sends_on_open: bool,
    enabled: bool,
    position: i64,
}

#[derive(Serialize)]
struct Mark {
    token: String,
    label: String,
}

#[derive(Serialize)]
struct Signature {
    content: String,
    sends_as_me: bool,
    placeholder: String,
    /// Who it is sent as, by the preview.
    me: String,
}

/// `None` when the bot doesn't answer.
pub async fn load(
    visit: &Visit,
    rights: &Rights,
    asked: Asked,
    guild_name: &str,
) -> Option<Macros> {
    let (answer, signature, config, roles) = tokio::join!(
        read_answer::<Answer>(tickets::macros::read(visit.engine(), visit.member.clone())),
        read_answer::<SignatureAnswer>(tickets::signature::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Config>(tickets::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        form_choices::roles(visit),
    );
    let macros = answer?.macros;
    let signature = signature.unwrap_or_default();
    let types = config
        .map(|config| types_of(&config.ticket_types))
        .unwrap_or_default();
    let id = visit.guild_id();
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
                id,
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
        server: format!("/api/dashboard/guilds/{id}/tickets"),
        cards: macros
            .iter()
            .map(|each| Card::of(each, &tab, most, rights.deletes))
            .collect(),
        categories,
        new: format!("{tab}?macro=new"),
        emojis: editor.is_some().then(|| Emojis::of(id)),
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
fn types_of(saved: &serde_json::Value) -> Vec<Choice> {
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

impl Card {
    fn of(each: &Macro, tab: &str, most: f64, deletes: bool) -> Self {
        let body = |change: &dyn Fn(&mut Macro)| {
            let mut changed = each.clone();
            change(&mut changed);
            serde_json::to_string(&changed).unwrap_or_default()
        };
        let category = each.category.clone().filter(|name| !name.is_empty());
        let chips = [
            (each.set_ticket_type_id.is_some(), "tmac_sum_retype"),
            (each.add_role_id.is_some(), "tmac_sum_add_role"),
            (each.remove_role_id.is_some(), "tmac_sum_remove_role"),
            (each.request_satisfaction, "tmac_sum_survey"),
            (each.close_ticket, "tmac_sum_close"),
        ];
        let words = [
            &each.name,
            category.as_deref().unwrap_or_default(),
            &each.content,
        ]
        .into_iter()
        .chain(each.keywords.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
        Self {
            id: each.id.clone(),
            name: each.name.clone(),
            emoji: each
                .emoji
                .as_deref()
                .filter(|emoji| !emoji.is_empty())
                .map(pieces),
            tone: category.as_deref().map_or("primary", tone_of),
            category,
            words,
            is_auto: each.auto_send_on_open,
            enabled: each.enabled,
            switched: body(&|changed| changed.enabled = !each.enabled),
            switch_label: text_with("tkm2_toggle", &[("name", &each.name)]),
            content: each.content.clone(),
            chips: chips
                .into_iter()
                .filter(|(is_on, _)| *is_on)
                .map(|(_, label)| text(label))
                .collect(),
            uses: if each.usage_count == 1 {
                text("tmac_uses_one")
            } else {
                text_with(
                    "tmac_uses_many",
                    &[("count", &each.usage_count.to_string())],
                )
            },
            bar: (each.usage_count as f64 / most * 100.0).round(),
            edit: format!("{tab}?macro={}", urlencoding::encode(&each.id)),
            copy: body(&|changed| {
                let name = text_with("tkm2_copy_name", &[("name", &each.name)]);
                changed.name = name.chars().take(LONGEST_NAME).collect();
            }),
            deletion: deletes.then(|| text_with("tmac_delete_desc", &[("name", &each.name)])),
        }
    }
}

/// The same color for the same name, from one visit to the next.
fn tone_of(name: &str) -> &'static str {
    let hash = name.encode_utf16().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    CATEGORY_TONES[hash as usize % CATEGORY_TONES.len()]
}

impl Editor {
    fn of(
        opened: Option<&Macro>,
        guild_id: &str,
        tab: &str,
        types: Vec<Choice>,
        roles: Vec<Choice>,
    ) -> Self {
        let server = format!("/api/dashboard/guilds/{guild_id}/tickets/macros");
        let owned = |value: &Option<String>| value.clone().unwrap_or_default();
        let content = opened.map(|each| each.content.clone()).unwrap_or_default();
        Self {
            title: text(if opened.is_some() {
                "tmac_edit_title"
            } else {
                "tmac_new"
            }),
            says: text(if opened.is_some() {
                "tmac_updated"
            } else {
                "tmac_created"
            }),
            writes: match opened {
                Some(each) => format!("PATCH {server}/{}", urlencoding::encode(&each.id)),
                None => format!("POST {server}"),
            },
            closes_to: tab.to_string(),
            name: opened.map(|each| each.name.clone()).unwrap_or_default(),
            category: opened.map(|each| owned(&each.category)).unwrap_or_default(),
            emoji: opened.map(|each| owned(&each.emoji)).unwrap_or_default(),
            longest: LONGEST,
            count: text_with(
                "tkm2_count",
                &[
                    ("count", &number(content.encode_utf16().count() as i64)),
                    ("max", &number(i64::from(LONGEST))),
                ],
            ),
            content,
            placeholder: text_with("tmac_content_ph", &[("user", "{user}")]),
            marks: VARIABLES
                .iter()
                .map(|name| Mark {
                    token: format!("{{{name}}}"),
                    label: format!("{{{name}}}"),
                })
                .collect(),
            types,
            picked_types: opened
                .map(|each| each.ticket_type_ids.clone())
                .unwrap_or_default(),
            roles,
            picked_roles: opened
                .map(|each| each.allowed_role_ids.clone())
                .unwrap_or_default(),
            keywords: opened
                .map(|each| each.keywords.join(", "))
                .unwrap_or_default(),
            retype: opened
                .map(|each| owned(&each.set_ticket_type_id))
                .unwrap_or_default(),
            adds_role: opened
                .map(|each| owned(&each.add_role_id))
                .unwrap_or_default(),
            removes_role: opened
                .map(|each| owned(&each.remove_role_id))
                .unwrap_or_default(),
            asks_rating: opened.is_some_and(|each| each.request_satisfaction),
            closes: opened.is_some_and(|each| each.close_ticket),
            sends_on_open: opened.is_some_and(|each| each.auto_send_on_open),
            enabled: opened.is_none_or(|each| each.enabled),
            position: opened.map_or(0, |each| each.position),
        }
    }
}
