//! `/dashboard/{guild_id}/migration`, as `Migration.svelte`: what Kotbo can take
//! over from a server already set up, in the order the questions come: which
//! bots are there, what was found on the server, and what is left to redo by
//! hand. Nothing is written before the staff ticks a proposal.
mod texts;

use runique::prelude::*;

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        discord_text::{Piece, pieces},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/bot_migration.html";
const PATH: &str = "/migration";

/// The settings an export may fill, by the bot's names.
const SETTINGS: [(&str, &str); 6] = [
    ("ticketCategory", "mig_set_ticket_category"),
    ("ticketLogChannel", "mig_set_ticket_logs"),
    ("welcomeChannel", "mig_set_welcome"),
    ("logChannel", "mig_set_logs"),
    ("suggestionChannel", "mig_set_suggestions"),
    ("moderatorRole", "mig_set_mod_role"),
];

const FEATURES: [(&str, &str); 8] = [
    ("tickets", "mig_feat_tickets"),
    ("welcome", "mig_feat_welcome"),
    ("reactionRoles", "mig_feat_reactionroles"),
    ("automod", "mig_feat_automod"),
    ("leveling", "mig_feat_leveling"),
    ("stats", "mig_feat_stats"),
    ("logs", "mig_feat_logs"),
    ("rules", "mig_feat_rules"),
];

// ── What the bot answers ────────────────────────────────────────────────────

/// What was found on the server. Also read by the setup (`onboarding/steps/migration.rs`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(in crate::pages::dashboard) struct Plan {
    bots: Vec<Bot>,
    findings: Vec<Finding>,
    manual_steps: Vec<ManualStep>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Bot {
    id: String,
    username: String,
    label: Option<String>,
    avatar_url: Option<String>,
    covers: Vec<String>,
    active_features: Vec<ActiveFeature>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ActiveFeature {
    feature: String,
    evidence: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Finding {
    key: String,
    feature: String,
    title: String,
    detail: String,
    action: Option<String>,
    entities: Vec<Entity>,
    payload: Option<Payload>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entity {
    id: String,
    name: String,
}

/// What was read in the server's messages, as it will be written.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Payload {
    Welcome {
        message: String,
    },
    Rules {
        articles: Vec<Article>,
    },
    #[serde(rename_all = "camelCase")]
    TicketPanel {
        title: String,
        description: String,
        button_text: String,
        color: Option<String>,
        types: Vec<TicketType>,
    },
    ReactionRoles {
        title: String,
        options: Vec<RoleOption>,
    },
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Article {
    emoji: Option<String>,
    title: String,
    description: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TicketType {
    id: String,
    label: String,
    description: String,
    emoji: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RoleOption {
    emoji: String,
    label: String,
    role_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ManualStep {
    feature: String,
    label: String,
    why: String,
}

// ── What the page shows ─────────────────────────────────────────────────────

/// What `pages/dashboard/configuration/bot_migration.html` shows.
#[derive(Serialize)]
struct MigrationPage {
    api: String,
    setup: String,
    /// The bot didn't answer, or refused: the page says the scan is unavailable.
    plan: Option<ShownPlan>,
    /// The names of the settings an export may fill, for the script.
    settings: Vec<Setting>,
    applied: String,
    applied_partial: String,
    text: Texts,
}

#[derive(Serialize)]
struct Setting {
    id: &'static str,
    label: String,
}

#[derive(Serialize)]
pub(in crate::pages::dashboard) struct ShownPlan {
    bots: Vec<ShownBot>,
    findings: Vec<ShownFinding>,
    has_actions: bool,
    manual_steps: Vec<ManualStep2>,
}

#[derive(Serialize)]
struct ShownBot {
    id: String,
    name: String,
    /// Its own name, under the one Kotbo knows it by.
    username: Option<String>,
    avatar_url: Option<String>,
    is_known: bool,
    covers: Vec<Cover>,
    evidence: Vec<Evidence>,
}

/// A feature the bot can do; `is_active` when its trace was found here.
#[derive(Serialize)]
struct Cover {
    label: String,
    is_active: bool,
}

#[derive(Serialize)]
struct Evidence {
    feature: String,
    evidence: String,
}

#[derive(Serialize)]
struct ShownFinding {
    key: String,
    title: String,
    feature: String,
    detail: String,
    action: Option<String>,
    entities: Vec<String>,
    recovered: Option<Recovered>,
}

/// The content read again, folded under `summary`.
#[derive(Serialize)]
struct Recovered {
    kind: &'static str,
    summary: String,
    message: String,
    articles: Vec<ShownArticle>,
    title: String,
    description: String,
    color: String,
    types: Vec<ShownType>,
    no_topics: String,
    options: Vec<ShownOption>,
}

#[derive(Serialize)]
struct ShownArticle {
    emoji: Option<Vec<Piece>>,
    title: Vec<Piece>,
    /// `None` when it only repeats the title.
    description: Option<Vec<Piece>>,
}

#[derive(Serialize)]
struct ShownType {
    id: String,
    emoji: Vec<Piece>,
    label: String,
    description: String,
}

#[derive(Serialize)]
struct ShownOption {
    role_id: String,
    emoji: Vec<Piece>,
    label: String,
}

#[derive(Serialize)]
struct ManualStep2 {
    label: String,
    why: String,
}

fn feature_label(feature: &str) -> String {
    FEATURES
        .iter()
        .find(|(id, _)| *id == feature)
        .map_or_else(|| feature.to_string(), |(_, label)| text(label))
}

pub async fn migration(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, _state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let plan = visit.ask_bot::<Plan>(PATH).await;
    let page = MigrationPage {
        api: format!("/api/dashboard/guilds/{id}"),
        setup: link_to(id, "/setup"),
        plan: plan.map(shown),
        settings: SETTINGS
            .iter()
            .map(|(id, label)| Setting {
                id,
                label: text(label),
            })
            .collect(),
        applied: text_with("mig_applied", &[("applied", "{applied}")]),
        applied_partial: text_with(
            "mig_applied_partial",
            &[("applied", "{applied}"), ("skipped", "{skipped}")],
        ),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "migration", &page).await)
}

pub(in crate::pages::dashboard) fn shown(plan: Plan) -> ShownPlan {
    ShownPlan {
        has_actions: plan.findings.iter().any(|finding| finding.action.is_some()),
        bots: plan
            .bots
            .into_iter()
            .map(|bot| {
                let is_active = |feature: &str| {
                    bot.active_features
                        .iter()
                        .any(|entry| entry.feature == feature)
                };
                ShownBot {
                    name: bot.label.clone().unwrap_or_else(|| bot.username.clone()),
                    username: bot
                        .label
                        .as_ref()
                        .filter(|label| **label != bot.username)
                        .map(|_| bot.username.clone()),
                    avatar_url: bot
                        .avatar_url
                        .clone()
                        .filter(|url| url.starts_with("https://cdn.discordapp.com/")),
                    is_known: bot.label.is_some(),
                    covers: bot
                        .covers
                        .iter()
                        .map(|feature| Cover {
                            label: feature_label(feature),
                            is_active: is_active(feature),
                        })
                        .collect(),
                    evidence: bot
                        .active_features
                        .iter()
                        .map(|entry| Evidence {
                            feature: feature_label(&entry.feature),
                            evidence: entry.evidence.clone(),
                        })
                        .collect(),
                    id: bot.id,
                }
            })
            .collect(),
        findings: plan
            .findings
            .into_iter()
            .map(|finding| ShownFinding {
                feature: feature_label(&finding.feature),
                entities: finding
                    .entities
                    .into_iter()
                    .map(|entity| entity.name)
                    .collect(),
                recovered: finding.payload.map(recovered),
                key: finding.key,
                title: finding.title,
                detail: finding.detail,
                action: finding.action,
            })
            .collect(),
        manual_steps: plan
            .manual_steps
            .into_iter()
            .map(|step| ManualStep2 {
                label: step.label,
                why: step.why,
            })
            .collect(),
    }
}

fn recovered(payload: Payload) -> Recovered {
    let mut shown = Recovered {
        kind: "",
        summary: String::new(),
        message: String::new(),
        articles: Vec::new(),
        title: String::new(),
        description: String::new(),
        color: String::new(),
        types: Vec::new(),
        no_topics: String::new(),
        options: Vec::new(),
    };
    match payload {
        Payload::Welcome { message } => {
            shown.kind = "welcome";
            shown.summary = text("obx_rcv_welcome");
            shown.message = message;
        }
        Payload::Rules { articles } => {
            shown.kind = "rules";
            shown.summary = text_with("obx_rcv_rules", &[("count", &articles.len().to_string())]);
            shown.articles = articles
                .into_iter()
                .map(|article| ShownArticle {
                    emoji: article
                        .emoji
                        .filter(|emoji| !emoji.is_empty())
                        .map(|emoji| pieces(&emoji)),
                    description: (article.description != article.title)
                        .then(|| pieces(&article.description)),
                    title: pieces(&article.title),
                })
                .collect();
        }
        Payload::TicketPanel {
            title,
            description,
            button_text,
            color,
            types,
        } => {
            shown.kind = "ticketPanel";
            shown.summary = if types.is_empty() {
                text("obx_rcv_panel")
            } else {
                text_with(
                    "obx_rcv_panel_topics",
                    &[("count", &types.len().to_string())],
                )
            };
            shown.title = title;
            shown.description = description;
            // Only a colour goes in a style.
            shown.color = color
                .filter(|color| {
                    color.len() == 7
                        && color.starts_with('#')
                        && color[1..].chars().all(|digit| digit.is_ascii_hexdigit())
                })
                .unwrap_or_else(|| "#5865F2".to_string());
            shown.no_topics = text_with("obx_rcv_no_topics", &[("button", &button_text)]);
            shown.types = types
                .into_iter()
                .map(|kind| ShownType {
                    emoji: pieces(&kind.emoji),
                    id: kind.id,
                    label: kind.label,
                    description: kind.description,
                })
                .collect();
        }
        Payload::ReactionRoles { title, options } => {
            shown.kind = "reactionRoles";
            shown.summary = text_with("obx_rcv_roles", &[("count", &options.len().to_string())]);
            shown.title = title;
            shown.options = options
                .into_iter()
                .map(|option| ShownOption {
                    emoji: pieces(&option.emoji),
                    role_id: option.role_id,
                    label: option.label,
                })
                .collect();
        }
    }
    shown
}
