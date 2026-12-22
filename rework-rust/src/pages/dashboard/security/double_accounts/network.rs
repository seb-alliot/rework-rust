//! The map of the suspects and their alts, laid out by `double_accounts_network.js`.
use runique::prelude::*;

use super::detections::Detection;

/// What the page's script draws.
#[derive(Serialize)]
pub struct Network {
    nodes: Vec<Node>,
    links: Vec<Link>,
}

#[derive(Serialize)]
struct Node {
    id: String,
    label: String,
    avatar: Option<String>,
    score: i64,
    /// `suspect` or `alt`.
    kind: &'static str,
}

#[derive(Serialize)]
struct Link {
    source: String,
    target: String,
    reasons: Vec<LinkReason>,
    score: i64,
}

#[derive(Serialize)]
struct LinkReason {
    label: String,
    score: i64,
    detail: String,
}

impl Network {
    /// Keyed by the member's id: Svelte read a `userId` the list doesn't have,
    /// which put every suspect in one node.
    pub fn of(found: &[Detection]) -> Self {
        let mut nodes: Vec<Node> = Vec::new();
        let mut links: Vec<Link> = Vec::new();
        for d in found {
            if !nodes.iter().any(|node| node.id == d.id) {
                nodes.push(Node {
                    id: d.id.clone(),
                    label: d.name().to_string(),
                    avatar: d.avatar_url.clone(),
                    score: d.score(),
                    kind: "suspect",
                });
            }
            for alt in &d.suspected_alts {
                if !nodes.iter().any(|node| node.id == alt.user_id) {
                    nodes.push(Node {
                        id: alt.user_id.clone(),
                        label: alt.username.clone().unwrap_or_else(|| alt.user_id.clone()),
                        avatar: alt.avatar_url.clone(),
                        score: 0,
                        kind: "alt",
                    });
                }
                let exists = links.iter().any(|link| {
                    (link.source == d.id && link.target == alt.user_id)
                        || (link.source == alt.user_id && link.target == d.id)
                });
                if !exists {
                    links.push(Link {
                        source: d.id.clone(),
                        target: alt.user_id.clone(),
                        reasons: d
                            .evidence
                            .iter()
                            .flat_map(|evidence| &evidence.reasons)
                            .filter(|reason| {
                                reason.matched_user_id.as_deref() == Some(alt.user_id.as_str())
                            })
                            .map(|reason| LinkReason {
                                label: reason.label.clone(),
                                score: reason.score,
                                detail: reason.detail.clone().unwrap_or_default(),
                            })
                            .collect(),
                        score: d.score(),
                    });
                }
            }
        }
        Self { nodes, links }
    }
}
