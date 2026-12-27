//! The tile of a finding.
use runique::prelude::*;

use super::{report::Finding, report_filters::severity};
use tools::{page::page_links::link_to, writing::translated_texts::text};

#[derive(Serialize)]
pub(super) struct FindingTile<'a> {
    title: &'a str,
    tone: &'static str,
    icon: &'static str,
    is_wide: bool,
    weight: i64,
    category: &'a str,
    /// The detail, its `**bold**` and its `` `code` `` read: `text`, `strong`
    /// or `code`, then the words.
    detail: Vec<(&'static str, &'a str)>,
    entities: Vec<EntityChip<'a>>,
    more: i64,
    recommendation: Option<&'a str>,
    fix: Option<FixButton<'a>>,
    link: Option<(String, &'a str)>,
}

#[derive(Serialize)]
struct EntityChip<'a> {
    name: String,
    title: &'a str,
}

#[derive(Serialize)]
struct FixButton<'a> {
    label: &'a str,
    /// The finding it fixes.
    id: &'a str,
    confirms: Option<String>,
}

pub(super) fn finding_tile<'a>(
    finding: &'a Finding,
    category: &'a str,
    guild: &str,
) -> FindingTile<'a> {
    let (_, icon, tone, cap, is_wide) = severity(&finding.severity);
    FindingTile {
        title: &finding.title,
        tone,
        icon,
        is_wide,
        weight: finding.weight,
        category,
        detail: detail_parts(&finding.detail),
        entities: finding
            .entities
            .iter()
            .take(cap)
            .map(|entity| EntityChip {
                name: format!(
                    "{}{}",
                    match entity.kind.as_str() {
                        "channel" => "#",
                        "role" => "@",
                        _ => "",
                    },
                    entity.name
                ),
                title: entity.detail.as_ref().unwrap_or(&entity.id),
            })
            .collect(),
        more: if cap == 0 {
            0
        } else {
            finding.entities.len().saturating_sub(cap) as i64
        },
        recommendation: finding.recommendation.as_deref(),
        fix: finding.fix.as_ref().map(|fix| FixButton {
            label: &fix.label,
            id: &finding.id,
            confirms: fix
                .risky
                .then(|| format!("{}\n\n{}", fix.label, text("sax_risky_desc"))),
        }),
        link: finding
            .link
            .as_ref()
            .map(|link| (link_to(guild, &link.href), link.label.as_str())),
    }
}

/// `renderDetail`: the `**bold**` and the `` `code` `` of a detail.
fn detail_parts(detail: &str) -> Vec<(&'static str, &str)> {
    let mut parts = Vec::new();
    let mut rest = detail;
    loop {
        let next = [("**", "strong"), ("`", "code")]
            .into_iter()
            .filter_map(|(mark, kind)| {
                let start = rest.find(mark)?;
                let end = rest[start + mark.len()..].find(mark)?;
                (end > 0).then_some((start, mark, kind, end))
            })
            .min_by_key(|(start, ..)| *start);
        let Some((start, mark, kind, end)) = next else {
            if !rest.is_empty() {
                parts.push(("text", rest));
            }
            return parts;
        };
        if start > 0 {
            parts.push(("text", &rest[..start]));
        }
        let inner = start + mark.len();
        parts.push((kind, &rest[inner..inner + end]));
        rest = &rest[inner + end + mark.len()..];
    }
}
