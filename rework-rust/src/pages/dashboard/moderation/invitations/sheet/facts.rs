//! The badges and the facts in the column of the sheet.
use super::{Opened, people::optional_day, views::Fact};
use crate::saved::Details;
use pages_core::dashboard::shared::{
    people::{identity_card::Badge, shown_members::ShownMember},
    writing::translated_texts::{number, text},
};

pub(super) fn badges(details: &Details) -> Vec<Badge> {
    let invite = &details.invite;
    [
        details
            .default_invite
            .as_ref()
            .filter(|default| default.is_this)
            .map(|_| (text("d7_inv_default_badge"), "success", "star")),
        invite
            .source_label
            .clone()
            .filter(|name| !name.is_empty())
            .map(|name| (name, "primary", "tag")),
        invite
            .is_suspended
            .then(|| (text("d7_inv_suspended_label"), "warning", "")),
        invite
            .is_deleted
            .then(|| (text("d7_inv_deleted_label"), "danger", "")),
        invite
            .is_temporary
            .then(|| (text("d7_inv_temporary"), "neutral", "")),
    ]
    .into_iter()
    .flatten()
    .map(|(label, tone, icon)| Badge { label, tone, icon })
    .collect()
}

pub(super) fn facts(details: &Details, creator: Option<&ShownMember>, at: &Opened) -> Vec<Fact> {
    let invite = &details.invite;
    let rank = details
        .ranking
        .as_ref()
        .and_then(|ranking| Some(format!("#{} / {}", ranking.rank?, ranking.total_codes)));
    [
        Some(Fact {
            label: text("d7_inv_creator"),
            value: invite
                .inviter_tag
                .clone()
                .unwrap_or_else(|| text("d7_unknown")),
            href: creator.and_then(|creator| creator.file.clone()),
        }),
        invite.inviter_id.clone().map(|id| Fact {
            label: text("d7_inv_id"),
            value: id,
            href: None,
        }),
        Some(Fact {
            label: text("d7_inv_source_label"),
            value: invite
                .source_label
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| text("d7_inv_source_none")),
            href: Some(at.asked.with(at.here, &[("view", Some("temporalite"))])),
        }),
        Some(Fact {
            label: text("d7_inv_created_on"),
            value: optional_day(invite.created_at, at.zone),
            href: None,
        }),
        Some(Fact {
            label: text("d7_inv_uses"),
            value: format!(
                "{} / {}",
                number(invite.uses),
                invite
                    .max_uses
                    .map_or_else(|| "∞".to_string(), |max| max.to_string())
            ),
            href: None,
        }),
        Some(Fact {
            label: text("d7_inv_expires"),
            value: optional_day(invite.expires_at, at.zone),
            href: None,
        }),
        rank.map(|rank| Fact {
            label: text("d7_inv_ranking_title"),
            value: rank,
            href: None,
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}
