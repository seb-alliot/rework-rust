//! Who the member talks with, from the messages and the reactions of the journal.
use runique::prelude::*;

use base_cache::member_directory;
use entities_settings::dashboard_audit_log::Model;

const MOST_SHOWN: usize = 40;

#[derive(Serialize)]
pub(super) struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(Serialize)]
struct Node {
    id: String,
    label: String,
    /// `user` for the member, `target` for the others.
    #[serde(rename = "type")]
    kind: &'static str,
    avatar: Option<String>,
}

#[derive(Serialize)]
struct Edge {
    from: String,
    to: String,
    #[serde(rename = "type")]
    kind: &'static str,
    count: usize,
}

/// What ties two members, in the order the graph lists them.
const TIES: [&str; 3] = ["mention", "reply", "reaction"];
const MENTION: usize = 0;
const REPLY: usize = 1;
const REACTION: usize = 2;

/// How many of each of [`TIES`].
type Counted = [usize; 3];

/// Someone told something to somebody.
struct Told {
    from: String,
    to: String,
    tie: usize,
}

/// The member at the centre of the graph.
pub(super) struct Centre<'a> {
    pub user_id: &'a str,
    pub name: String,
    pub avatar: Option<String>,
}

pub(super) async fn graph(
    engine: &AEngine,
    guild_id: &str,
    centre: Centre<'_>,
    logs: &[Model],
) -> Graph {
    let user_id = centre.user_id;
    let told: Vec<Told> = logs.iter().flat_map(told_in).collect();
    let mut others = Pairs::default();
    for Told { from, to, tie } in &told {
        if from == user_id && to != user_id {
            others.count(to.clone(), *tie);
        } else if from != user_id && to == user_id {
            others.count(from.clone(), *tie);
        }
    }
    let mut others = others.0;
    others.sort_by_key(|(_, counted)| std::cmp::Reverse(counted.iter().sum::<usize>()));
    others.truncate(MOST_SHOWN);

    let shown: Vec<&str> = others.iter().map(|(id, _)| id.as_str()).collect();
    let mut among_them = Pairs::default();
    for Told { from, to, tie } in &told {
        if from != to && shown.contains(&from.as_str()) && shown.contains(&to.as_str()) {
            among_them.count((from.min(to).clone(), from.max(to).clone()), *tie);
        }
    }

    let known = member_directory::members(engine, guild_id, &shown).await;
    let mut nodes = vec![Node {
        id: user_id.to_string(),
        label: centre.name,
        kind: "user",
        avatar: centre.avatar,
    }];
    nodes.extend(shown.iter().map(|id| {
        let known = known.get(*id);
        Node {
            id: (*id).to_string(),
            label: known.map_or_else(|| format!("User {id}"), |known| known.username.clone()),
            kind: "target",
            avatar: known.and_then(|known| known.avatar_url.clone()),
        }
    }));
    let of_member = others
        .iter()
        .flat_map(|(other, counted)| edges(user_id, other, counted));
    let of_others = among_them
        .0
        .iter()
        .flat_map(|((from, to), counted)| edges(from, to, counted));
    Graph {
        edges: of_member.chain(of_others).collect(),
        nodes,
    }
}

/// What was counted of each, in the order they were met.
struct Pairs<K>(Vec<(K, Counted)>);

impl<K> Default for Pairs<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: PartialEq> Pairs<K> {
    fn count(&mut self, key: K, tie: usize) {
        if let Some((_, counted)) = self.0.iter_mut().find(|(known, _)| *known == key) {
            counted[tie] += 1;
            return;
        }
        let mut counted = Counted::default();
        counted[tie] = 1;
        self.0.push((key, counted));
    }
}

fn edges(from: &str, to: &str, counted: &Counted) -> Vec<Edge> {
    let ties = TIES.iter().zip(counted).filter(|(_, count)| **count > 0);
    ties.map(|(kind, count)| Edge {
        from: from.to_string(),
        to: to.to_string(),
        kind: *kind,
        count: *count,
    })
    .collect()
}

/// What an entry of the journal tells: a message, or a reaction.
fn told_in(log: &Model) -> Vec<Told> {
    static CONTENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"Contenu: (.*)"));
    static MENTIONED: LazyLock<Regex> = LazyLock::new(|| pattern(r"<@!?([0-9]+)>"));
    static ANSWERED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Réponse à:\s*<@!?([0-9]+)>"));
    static REACTED_TO: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)Cible:\s*.*?\(<@!?([0-9]+)>\)"));

    let Some(from) = author_of(&log.user) else {
        return Vec::new();
    };
    let details = log.details.as_str();
    let first = |pattern: &Regex| Some(pattern.captures(details)?[1].to_string());
    let mut told: Vec<(String, usize)> = Vec::new();
    match (log.module.as_str(), log.action.as_str()) {
        ("Messages", "Message envoyé") => {
            let content = first(&CONTENT).unwrap_or_else(|| details.to_string());
            for mention in MENTIONED.captures_iter(&content) {
                let mention = (mention[1].to_string(), MENTION);
                // Named several times in a message, they are still told once.
                if !told.contains(&mention) {
                    told.push(mention);
                }
            }
            told.extend(first(&ANSWERED).map(|to| (to, REPLY)));
        }
        ("Interactions", "Réaction ajoutée") => {
            told.extend(first(&REACTED_TO).map(|to| (to, REACTION)));
        }
        _ => {}
    }
    let told = told.into_iter().map(|(to, tie)| Told {
        from: from.clone(),
        to,
        tie,
    });
    told.collect()
}

/// Who an entry is about: `name (<@id>)`, or the identifier alone.
fn author_of(user: &str) -> Option<String> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| pattern(r"\(<@([0-9]+)>\)"));

    if let Some(named) = NAMED.captures(user) {
        return Some(named[1].to_string());
    }
    let is_identifier = !user.is_empty() && user.bytes().all(|byte| byte.is_ascii_digit());
    is_identifier.then(|| user.to_string())
}

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("a valid pattern")
}
