//! The map of the suspects and their alts, laid out by `double_accounts_network.js`.
use std::collections::HashSet;

use runique::prelude::*;

use super::detections::Detection;

/// What the page's script draws.
#[derive(Serialize)]
pub struct Network<'a> {
    nodes: Vec<Node<'a>>,
    links: Vec<Link<'a>>,
}

#[derive(Serialize)]
struct Node<'a> {
    id: &'a str,
    label: &'a str,
    avatar: Option<&'a str>,
    score: i64,
    /// `suspect` or `alt`.
    kind: &'static str,
}

#[derive(Serialize)]
struct Link<'a> {
    source: &'a str,
    target: &'a str,
    reasons: Vec<LinkReason<'a>>,
    score: i64,
}

#[derive(Serialize)]
struct LinkReason<'a> {
    label: &'a str,
    score: i64,
    detail: &'a str,
}

impl<'a> Network<'a> {
    /// Keyed by the member's id: Svelte read a `userId` the list doesn't have,
    /// which put every suspect in one node.
    pub fn of(found: &'a [Detection]) -> Self {
        let mut nodes = Vec::new();
        let mut links = Vec::new();
        let mut placed: HashSet<&str> = HashSet::new();
        // Both ways round: a link is drawn once.
        let mut linked: HashSet<(&str, &str)> = HashSet::new();
        for suspect in found {
            if placed.insert(&suspect.id) {
                nodes.push(Node {
                    id: &suspect.id,
                    label: suspect.name(),
                    avatar: suspect.avatar_url.as_deref(),
                    score: suspect.score(),
                    kind: "suspect",
                });
            }
            for alt in &suspect.suspected_alts {
                if placed.insert(&alt.user_id) {
                    nodes.push(Node {
                        id: &alt.user_id,
                        label: alt.username.as_ref().unwrap_or(&alt.user_id),
                        avatar: alt.avatar_url.as_deref(),
                        score: 0,
                        kind: "alt",
                    });
                }
                if linked.contains(&(alt.user_id.as_str(), suspect.id.as_str()))
                    || !linked.insert((&suspect.id, &alt.user_id))
                {
                    continue;
                }
                links.push(Link {
                    source: &suspect.id,
                    target: &alt.user_id,
                    reasons: reasons_between(suspect, &alt.user_id),
                    score: suspect.score(),
                });
            }
        }
        Self { nodes, links }
    }
}

fn reasons_between<'a>(suspect: &'a Detection, alt_id: &str) -> Vec<LinkReason<'a>> {
    let reasons = suspect
        .evidence
        .iter()
        .flat_map(|evidence| &evidence.reasons);
    reasons
        .filter(|reason| reason.matched_user_id.as_deref() == Some(alt_id))
        .map(|reason| LinkReason {
            label: &reason.label,
            score: reason.score,
            detail: reason.detail.as_deref().unwrap_or_default(),
        })
        .collect()
}
