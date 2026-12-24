//! The plan as the page shows it.
use runique::prelude::*;

use super::plan::{Payload, Plan};
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{text, text_with},
};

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

#[derive(Serialize)]
pub struct ShownPlan {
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

pub fn shown_plan(plan: Plan) -> ShownPlan {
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
