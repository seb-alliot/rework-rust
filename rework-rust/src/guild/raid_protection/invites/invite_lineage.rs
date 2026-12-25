//! `GET /raid-protection/lineage/{user_id}`: who invited a member, up to the
//! root, and whom they brought in. A newcomer invited by someone banned
//! deserves more caution; a raider unmasked rarely came alone.
//!
//! Putting a whole branch in quarantine stays with the bot: it acts on
//! Discord.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{Doing, enter};
use base::common::web::response::Failure;
use entities_measures::member_invite as invite;
use entities_sanctions::sanction::{self, SanctionType};
use guild_core::{access::Own, network::data_server};

/// How far up and down the tree is walked: beyond it a link means nothing.
const DEEPEST: usize = 8;
/// The latest arrivals the tree is built from.
const MOST_ARRIVALS: u64 = 50_000;
const MOST_SANCTIONS: u64 = 10_000;
/// What being invited by a sanctioned member costs in trust, by distance:
/// 60 halved at each step, nothing under 5.
const PENALTIES: [u8; 4] = [60, 30, 15, 8];

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Who invited whom on a server.
struct Tree {
    inviter_of: HashMap<String, String>,
    /// In the order they arrived, the latest first; someone who came back
    /// through the same member is there twice.
    invited_by: HashMap<String, Vec<String>>,
}

impl Tree {
    /// `arrivals` are (member, who invited them), the latest first: of two
    /// arrivals of a member, the oldest tells who invited them.
    fn of(arrivals: Vec<(String, Option<String>)>) -> Self {
        let mut tree = Self {
            inviter_of: HashMap::new(),
            invited_by: HashMap::new(),
        };
        for (member, inviter) in arrivals {
            let Some(inviter) = inviter.filter(|inviter| !inviter.is_empty() && *inviter != member)
            else {
                continue;
            };
            tree.invited_by
                .entry(inviter.clone())
                .or_default()
                .push(member.clone());
            tree.inviter_of.insert(member, inviter);
        }
        tree
    }

    /// From who invited `member` up to the root. Members who invited each
    /// other after leaving and coming back make a loop: the walk stops there.
    fn ancestors(&self, member: &str) -> Vec<&str> {
        let mut chain: Vec<&str> = Vec::new();
        let mut current = self.inviter_of.get(member);
        while let Some(inviter) = current {
            if chain.len() >= DEEPEST || inviter == member || chain.contains(&inviter.as_str()) {
                break;
            }
            chain.push(inviter);
            current = self.inviter_of.get(inviter);
        }
        chain
    }

    /// Everyone `root` brought in, directly or through those they invited,
    /// the closest first.
    fn descendants(&self, root: &str) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::from([root]);
        let mut generation: Vec<&str> = vec![root];
        for _ in 0..DEEPEST {
            let mut next: Vec<&str> = Vec::new();
            for parent in &generation {
                for child in self.invited_by.get(*parent).into_iter().flatten() {
                    if seen.insert(child) {
                        found.push(child);
                        next.push(child);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            generation = next;
        }
        found
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // The arrivals are counted server by server; the sanctions are shared
    // inside a network.
    let (arrivals, sanctioned) = tokio::join!(
        invite::Entity::find()
            .select_only()
            .columns([invite::Column::UserId, invite::Column::InviterId])
            .filter(invite::Column::GuildId.eq(member.guild_id.as_str()))
            .order_by_desc(invite::Column::JoinedAt)
            .limit(MOST_ARRIVALS)
            .into_tuple::<(String, Option<String>)>()
            .all(db),
        sanctioned(db, &data_id),
    );
    let tree = Tree::of(arrivals?);

    let chain = tree.ancestors(&user_id);
    let descendants = tree.descendants(&user_id);
    let nearest = chain
        .iter()
        .position(|ancestor| sanctioned.contains(*ancestor));
    let trust = match nearest {
        Some(steps) => json!({
            "penalty": PENALTIES.get(steps).copied().unwrap_or(0),
            "taintedBy": chain[steps],
            "depth": steps + 1,
            "chainLength": chain.len(),
        }),
        None => json!({
            "penalty": 0,
            "taintedBy": null,
            "depth": 0,
            "chainLength": chain.len(),
        }),
    };
    let report = json!({
        "userId": user_id,
        "chain": chain,
        "trust": trust,
        "directInvites": tree.invited_by.get(&user_id).map_or(0, Vec::len),
        "totalDescendants": descendants.len(),
        "taintedDescendants": descendants
            .iter()
            .filter(|descendant| sanctioned.contains(**descendant))
            .count(),
    });
    Ok(Json(json!({ "report": report })).into_response())
}

/// The members banned or kicked from the server: who they invited inherits
/// some of the distrust. Nobody when the sanctions can't be read, as in the
/// bot.
async fn sanctioned(db: &ADb, data_id: &str) -> HashSet<String> {
    let members: Result<Vec<String>, DbErr> = sanction::Entity::find()
        .select_only()
        .column(sanction::Column::TargetUserId)
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Kind.is_in([
            SanctionType::Ban,
            SanctionType::Softban,
            SanctionType::Kick,
            SanctionType::TempBan,
        ]))
        .limit(MOST_SANCTIONS)
        .into_tuple()
        .all(db)
        .await;
    members.unwrap_or_default().into_iter().collect()
}
