//! The tab of the provenances.
use runique::prelude::*;

use super::{
    figures::{Counted, retention, retention_tone, share},
    invites_tab::{Where, named_source},
};
use crate::saved::Tag;
use pages_core::dashboard::shared::figures::tiles::TagJoins;
use pages_core::dashboard::shared::writing::translated_texts::{number, percent, text, text_with};

pub struct Source<'a> {
    pub(super) name: String,
    invites: Vec<&'a Counted<'a>>,
    pub(super) joined: i64,
    pub(super) left: i64,
}

/// The invitations under one name, the case aside, the best first.
pub fn sources<'a>(invites: &'a [Counted<'a>]) -> Vec<Source<'a>> {
    let mut sources: Vec<Source> = Vec::new();
    for one in invites {
        let Some(name) = named_source(one.invite) else {
            continue;
        };
        let key = name.to_lowercase();
        let at = sources
            .iter()
            .position(|source| source.name.to_lowercase() == key);
        let source = match at {
            Some(at) => &mut sources[at],
            None => {
                sources.push(Source {
                    name: name.to_string(),
                    invites: Vec::new(),
                    joined: 0,
                    left: 0,
                });
                sources.last_mut().expect("just pushed")
            }
        };
        source.invites.push(one);
        source.joined += one.joined;
        source.left += one.left;
    }
    sources.sort_by(|a, b| b.joined.cmp(&a.joined).then_with(|| a.name.cmp(&b.name)));
    sources
}

#[derive(Serialize)]
pub struct SourcesTab {
    tag: Option<TagJoins>,
    /// The overview of the tag was read: the card shows, empty or not.
    has_tag_card: bool,
    leading: Option<Leading>,
    editing: Option<Editing>,
    performance: String,
    coverage: String,
    rows: Vec<SourceRow>,
    untracked: Option<Untracked>,
}

#[derive(Serialize)]
struct Leading {
    name: String,
    joins: String,
}

/// The provenance of one invitation, being named.
#[derive(Serialize)]
pub struct Editing {
    pub code: String,
    pub title: String,
    pub value: String,
    pub closes_to: String,
}

#[derive(Serialize)]
struct SourceRow {
    rank: usize,
    name: String,
    /// The length of its bar, against the first.
    bar: i64,
    codes: Vec<CodeLink>,
    joined: String,
    stayed: String,
    retention: String,
    retention_tone: &'static str,
}

#[derive(Serialize)]
struct CodeLink {
    code: String,
    title: String,
    href: String,
}

#[derive(Serialize)]
struct Untracked {
    said: String,
    codes: Vec<CodeLink>,
}

pub fn sources_tab(
    invites: &[Counted],
    sources: &[Source],
    total_joined: i64,
    tag: Option<Option<Tag>>,
    at: &Where,
    may_manage: bool,
) -> SourcesTab {
    let tracked_invites = invites
        .iter()
        .filter(|one| named_source(one.invite).is_some())
        .count() as i64;
    let tracked_joins: i64 = sources.iter().map(|source| source.joined).sum();
    let leading_joins = sources.first().map_or(0, |source| source.joined);
    let link = |one: &Counted| CodeLink {
        code: one.invite.code.clone(),
        title: if may_manage {
            text_with("iv_rename_code", &[("code", &one.invite.code)])
        } else {
            one.invite.code.clone()
        },
        href: at
            .asked
            .with(at.here, &[("source", Some(one.invite.code.as_str()))]),
    };
    let untracked: Vec<CodeLink> = invites
        .iter()
        .filter(|one| named_source(one.invite).is_none())
        .map(link)
        .collect();
    let joins_text = |count: i64| {
        text_with(
            if count > 1 {
                "iv_join_other"
            } else {
                "iv_join_one"
            },
            &[("count", &count.to_string())],
        )
    };
    SourcesTab {
        has_tag_card: tag.is_some(),
        tag: tag.flatten().map(|tag| TagJoins {
            holders_label: text("tjc_holders"),
            holders_value: number(tag.holders),
            gained_label: text("tjc_gained"),
            gained_value: format!(
                "{}{}",
                if tag.gained > 0 { "+" } else { "" },
                number(tag.gained)
            ),
            unknown_label: text("tjc_unknown"),
            unknown_value: number(tag.unknown_joins),
            unknown_hint: text_with(
                "tjc_unknown_hint",
                &[
                    ("count", &number(tag.unknown_joins)),
                    (
                        "pct",
                        &tag.unknown_share
                            .map_or_else(|| "–".to_string(), |share| percent(share, 0)),
                    ),
                ],
            ),
            days_text: text_with("tjc_days", &[("days", &tag.days_measured.to_string())]),
        }),
        leading: sources.first().map(|source| Leading {
            name: source.name.clone(),
            joins: joins_text(source.joined),
        }),
        editing: editing(invites, at, may_manage),
        performance: text_with(
            if tracked_invites > 1 {
                "iv_named_link_other"
            } else {
                "iv_named_link_one"
            },
            &[
                ("count", &tracked_invites.to_string()),
                ("joins", &tracked_joins.to_string()),
            ],
        ),
        coverage: text_with(
            "iv_coverage",
            &[("percent", &share(tracked_joins, total_joined).to_string())],
        ),
        rows: sources
            .iter()
            .enumerate()
            .map(|(rank, source)| {
                let stayed = source.joined - source.left;
                let rate = retention(source.joined, source.left);
                SourceRow {
                    rank: rank + 1,
                    name: source.name.clone(),
                    bar: if leading_joins > 0 {
                        share(source.joined, leading_joins).max(5)
                    } else {
                        0
                    },
                    codes: source.invites.iter().map(|one| link(one)).collect(),
                    joined: number(source.joined),
                    stayed: number(stayed),
                    retention: format!("{rate}%"),
                    retention_tone: retention_tone(rate),
                }
            })
            .collect(),
        untracked: (!untracked.is_empty()).then(|| Untracked {
            said: text_with(
                if untracked.len() > 1 {
                    "iv_untracked_other"
                } else {
                    "iv_untracked_one"
                },
                &[("count", &untracked.len().to_string())],
            ),
            codes: untracked,
        }),
    }
}

/// The form of `?source=`, for who may name the invitations.
pub fn editing(invites: &[Counted], at: &Where, may_manage: bool) -> Option<Editing> {
    let code = at.asked.one("source").filter(|_| may_manage)?;
    let one = invites.iter().find(|one| one.invite.code == code)?;
    Some(Editing {
        code: one.invite.code.clone(),
        title: text_with("iv_naming_code", &[("code", &one.invite.code)]),
        value: one.invite.source_label.clone().unwrap_or_default(),
        closes_to: at.asked.with(at.here, &[("source", None)]),
    })
}
