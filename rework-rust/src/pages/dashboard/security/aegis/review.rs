//! The detections, to review first (`AegisReviewQueue.svelte`). Each says who,
//! where, which score, which emotion and what the bot did; the staff confirms
//! it, calls it a false positive (what the bot did alone is undone) or lifts
//! a slow mode.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::{emotion_label, points, zone_of};
use crate::pages::dashboard::{
    security::settings_cards::{self, Config},
    shared::{
        member_visit::Visit,
        shown_members::{MemberFiles, ShownMember},
        translated_texts::{date_and_time, text, text_with},
    },
};

const STATUSES: [(&str, &str); 5] = [
    ("PENDING", "aegis_filter_pending"),
    ("AUTO", "aegis_filter_auto"),
    ("CONFIRMED", "aegis_filter_confirmed"),
    ("DISMISSED", "aegis_filter_dismissed"),
    ("ALL", "aegis_filter_all"),
];

/// `/aegis/detections`: 30 by page.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    detections: Vec<Detection>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detection {
    id: String,
    guild_id: String,
    #[serde(default)]
    channel_id: String,
    message_id: Option<String>,
    author_id: String,
    target_user_id: Option<String>,
    kind: String,
    #[serde(default)]
    source: String,
    toxicity: Option<f64>,
    emotion: Option<String>,
    emotion_score: Option<f64>,
    excerpt: Option<String>,
    #[serde(default)]
    action: String,
    status: String,
    #[serde(default)]
    late: bool,
    evidence_url: Option<String>,
    restored_at: Option<String>,
    /// Kept as the bot writes it: the next page starts before it.
    created_at: String,
    author_name: Option<String>,
    author_avatar: Option<String>,
    target_name: Option<String>,
    channel_name: Option<String>,
}

#[derive(Serialize)]
pub struct Review {
    /// As `components/actions/filters.html` takes them.
    filters: Vec<Filter>,
    status: &'static str,
    /// The pages of detections shown.
    pages: u32,
    /// `None` when the bot doesn't answer.
    detections: Option<Vec<Shown>>,
    /// The address of one more page, when there is.
    more: Option<String>,
    may_review: bool,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    author: ShownMember,
    /// `toxic`, `harassment`, `conflict` or `distress`.
    kind: String,
    kind_label: String,
    /// What follows the kind: the source, the channel, the date.
    meta: Vec<String>,
    status: String,
    /// `None` when it has no score: `fallback` says why, for a toxic one.
    score: Option<i64>,
    zone: &'static str,
    fallback: bool,
    emotion: String,
    emotion_label: String,
    emotion_score: String,
    target: String,
    late: bool,
    excerpt: String,
    /// What is said in its place, when there is none.
    excerpt_missing: String,
    confirm: String,
    dismiss: String,
    /// Shown to who reviews: confirm it, dismiss it, lift its slow mode.
    can_confirm: bool,
    can_dismiss: bool,
    can_unslow: bool,
    message_url: Option<String>,
    evidence_url: Option<String>,
}

impl Review {
    #[allow(clippy::too_many_arguments)]
    pub async fn load(
        visit: &Visit,
        members: &MemberFiles<'_>,
        zone: &Tz,
        status: Option<&str>,
        pages: u32,
        config: &Config,
        may_review: bool,
    ) -> Self {
        let status = STATUSES
            .iter()
            .map(|(value, _)| *value)
            .find(|value| Some(*value) == status)
            .unwrap_or("PENDING");
        let mut found: Option<Vec<Detection>> = None;
        let mut has_more = false;
        for _ in 0..pages {
            let mut asked = Vec::new();
            if status != "ALL" {
                asked.push(format!("status={status}"));
            }
            if let Some(last) = found.as_ref().and_then(|found| found.last()) {
                asked.push(format!("before={}", urlencoding::encode(&last.created_at)));
            }
            let path = if asked.is_empty() {
                "/aegis/detections".to_string()
            } else {
                format!("/aegis/detections?{}", asked.join("&"))
            };
            let Some(page) = visit.ask_bot::<Page>(&path).await else {
                has_more = false;
                break;
            };
            found.get_or_insert_with(Vec::new).extend(page.detections);
            has_more = page.has_more;
            if !has_more {
                break;
            }
        }
        let here = |status: &str, pages: u32| {
            let pages = if pages > 1 {
                format!("&pages={pages}")
            } else {
                String::new()
            };
            format!("?sub=review&status={status}{pages}")
        };
        let review = settings_cards::whole(config, "reviewThreshold").unwrap_or(80);
        let auto = settings_cards::whole(config, "autoThreshold").unwrap_or(95);
        let more = (has_more && pages < 10).then(|| here(status, pages + 1));
        Self {
            filters: STATUSES
                .iter()
                .map(|(value, label)| Filter {
                    label: text(label),
                    href: here(value, 1),
                    active: *value == status,
                })
                .collect(),
            status,
            pages,
            detections: found.map(|found| {
                found
                    .into_iter()
                    .map(|detection| shown(detection, members, zone, review, auto, may_review))
                    .collect()
            }),
            more,
            may_review,
        }
    }
}

fn shown(
    d: Detection,
    members: &MemberFiles<'_>,
    zone: &Tz,
    review: i64,
    auto: i64,
    may_review: bool,
) -> Shown {
    let score = d.toxicity.map(points);
    let mut meta = Vec::new();
    if d.source == "EDIT" {
        meta.push(text("aegis_source_EDIT"));
    }
    if d.source == "NICKNAME" {
        meta.push(text("aegis_source_NICKNAME"));
    } else {
        meta.push(format!(
            "#{}",
            d.channel_name
                .clone()
                .unwrap_or_else(|| text("aegis_unknown_channel"))
        ));
    }
    if let Ok(date) = DateTime::parse_from_rfc3339(&d.created_at) {
        meta.push(date_and_time(&date.with_timezone(&Utc), zone));
    }
    let mut status = match d.status.as_str() {
        "PENDING" | "AUTO" | "CONFIRMED" | "DISMISSED" => {
            text(&format!("aegis_status_{}", d.status))
        }
        other => other.to_string(),
    };
    if d.action != "NONE" && d.action != "REVIEW" {
        status = format!("{status} · {}", action_label(&d.action));
    }
    let can_unslow = d.kind == "CONFLICT"
        && d.action == "SLOWMODE"
        && d.restored_at.is_none()
        && d.status != "DISMISSED";
    let toxic = d.kind == "TOXIC";
    let message_url = d
        .message_id
        .as_ref()
        .filter(|_| d.status != "AUTO" && d.source != "NICKNAME")
        .map(|message| {
            format!(
                "https://discord.com/channels/{}/{}/{message}",
                d.guild_id, d.channel_id
            )
        });
    Shown {
        author: members.show(
            &d.author_id,
            d.author_name.as_deref(),
            d.author_avatar.as_deref(),
        ),
        kind: d.kind.to_lowercase(),
        kind_label: match d.kind.as_str() {
            "TOXIC" | "HARASSMENT" | "CONFLICT" | "DISTRESS" => {
                text(&format!("aegis_kind_{}", d.kind))
            }
            other => other.to_string(),
        },
        meta,
        status,
        zone: score.map_or("none", |score| zone_of(score, review, auto)),
        score,
        fallback: score.is_none() && toxic,
        emotion_label: d.emotion.as_deref().map(emotion_label).unwrap_or_default(),
        emotion: d.emotion.unwrap_or_default(),
        emotion_score: d
            .emotion_score
            .map(|score| format!(" · {} %", points(score)))
            .unwrap_or_default(),
        target: d
            .target_user_id
            .as_ref()
            .map(|id| {
                text_with(
                    "aegis_target",
                    &[("name", d.target_name.as_deref().unwrap_or(id))],
                )
            })
            .unwrap_or_default(),
        late: d.late,
        excerpt_missing: match (&d.excerpt, d.kind.as_str()) {
            (Some(_), _) | (None, "CONFLICT") => String::new(),
            _ if may_review => text("aegis_excerpt_expired"),
            _ => text("aegis_excerpt_hidden"),
        },
        excerpt: d.excerpt.unwrap_or_default(),
        confirm: text(if toxic {
            "aegis_confirm_toxic"
        } else {
            "aegis_confirm"
        }),
        dismiss: text(if d.kind == "DISTRESS" {
            "aegis_dismiss_distress"
        } else {
            "aegis_dismiss"
        }),
        can_confirm: may_review && d.status == "PENDING",
        can_dismiss: may_review && (d.status == "PENDING" || d.status == "AUTO"),
        can_unslow: may_review && can_unslow,
        message_url: message_url.filter(|_| may_review),
        evidence_url: d.evidence_url,
        id: d.id,
    }
}

fn action_label(action: &str) -> String {
    match action {
        "DELETE" | "WARN" | "TIMEOUT" | "NICKNAME_RESET" | "NICKNAME_WARN" | "NICKNAME_TIMEOUT"
        | "SLOWMODE" | "ALERT" | "REVIEW" => text(&format!("aegis_did_{action}")),
        _ => text("aegis_did_NONE"),
    }
}
