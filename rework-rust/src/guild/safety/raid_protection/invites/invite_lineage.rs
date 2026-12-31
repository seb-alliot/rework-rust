//! `GET /raid-protection/lineage/{user_id}`: who invited a member, up to the
//! root, and whom they brought in. A newcomer invited by someone banned
//! deserves more caution; a raider unmasked rarely came alone.
use runique::prelude::*;

use crate::{Doing, enter};
use base_web::response::{Failure, answer_of};
use entities_measures::member_invite as invite;
use entities_sanctions::sanction::{self, SanctionType};
use guild_core::{access::Own, network::data_server_of};

/// How far up and down the tree is walked: beyond it a link means nothing.
pub(super) const DEEPEST: usize = 8;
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

/// Somebody `inviter_id` brought in, `depth` steps under the member looked at.
#[derive(Clone, Copy)]
pub(super) struct Descendant<'a> {
    pub(super) user_id: &'a str,
    pub(super) inviter_id: &'a str,
    pub(super) depth: usize,
}

/// Who invited whom on a server.
pub(super) struct Tree<'a> {
    inviter_of: HashMap<&'a str, &'a str>,
    /// In the order they arrived, the latest first; someone who came back
    /// through the same member is there twice.
    invited_by: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Tree<'a> {
    /// `arrivals` are (member, who invited them), the latest first: of two
    /// arrivals of a member, the oldest tells who invited them.
    pub(super) fn of(arrivals: &'a [(String, Option<String>)]) -> Self {
        let mut tree = Self {
            inviter_of: HashMap::new(),
            invited_by: HashMap::new(),
        };
        for (member, inviter) in arrivals {
            let inviter = inviter.as_deref();
            let Some(inviter) = inviter.filter(|id| !id.is_empty() && id != member) else {
                continue;
            };
            tree.invited_by.entry(inviter).or_default().push(member);
            tree.inviter_of.insert(member, inviter);
        }
        tree
    }

    /// From who invited `member` up to the root. Members who invited each
    /// other after leaving and coming back make a loop: the walk stops there.
    fn ancestors(&self, member: &str) -> Vec<&'a str> {
        let mut chain: Vec<&str> = Vec::new();
        let mut current = self.inviter_of.get(member);
        while let Some(&inviter) = current {
            if chain.len() >= DEEPEST || inviter == member || chain.contains(&inviter) {
                break;
            }
            chain.push(inviter);
            current = self.inviter_of.get(inviter);
        }
        chain
    }

    /// Everyone `root` brought in, directly or through those they invited,
    /// the closest first, `deepest` steps down at the most.
    pub(super) fn descendants(&self, root: &'a str, deepest: usize) -> Vec<Descendant<'a>> {
        let mut found: Vec<Descendant<'a>> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::from([root]);
        let mut generation: Vec<&'a str> = vec![root];
        for depth in 1..=deepest {
            let mut next: Vec<&'a str> = Vec::new();
            for parent in &generation {
                for child in self.invited_by.get(*parent).into_iter().flatten() {
                    if seen.insert(child) {
                        found.push(Descendant {
                            user_id: child,
                            inviter_id: parent,
                            depth,
                        });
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lineage<'a> {
    user_id: &'a str,
    /// Who invited them, then who invited that one, up to the root.
    chain: &'a [&'a str],
    trust: Trust<'a>,
    direct_invites: usize,
    total_descendants: usize,
    tainted_descendants: usize,
}

/// What the closest sanctioned ancestor costs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trust<'a> {
    penalty: u8,
    tainted_by: Option<&'a str>,
    depth: usize,
    chain_length: usize,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    // The arrivals are counted server by server; the sanctions are shared
    // inside a network.
    let (arrivals, sanctioned) = tokio::join!(
        search!(invite::Entity => GuildId eq member.guild_id.as_str(), desc JoinedAt)
            .into_select()
            .select_only()
            .columns([invite::Column::UserId, invite::Column::InviterId])
            .limit(MOST_ARRIVALS)
            .into_tuple::<(String, Option<String>)>()
            .all(db),
        sanctioned(db, &data_id),
    );
    let arrivals = arrivals?;
    let tree = Tree::of(&arrivals);

    let chain = tree.ancestors(&user_id);
    let descendants = tree.descendants(&user_id, DEEPEST);
    let nearest = chain
        .iter()
        .position(|ancestor| sanctioned.contains(*ancestor));
    let penalty = nearest.and_then(|steps| PENALTIES.get(steps));
    let report = Lineage {
        user_id: &user_id,
        chain: &chain,
        trust: Trust {
            penalty: penalty.copied().unwrap_or(0),
            tainted_by: nearest.map(|steps| chain[steps]),
            depth: nearest.map_or(0, |steps| steps + 1),
            chain_length: chain.len(),
        },
        direct_invites: tree.invited_by.get(user_id.as_str()).map_or(0, Vec::len),
        total_descendants: descendants.len(),
        tainted_descendants: descendants
            .iter()
            .filter(|descendant| sanctioned.contains(descendant.user_id))
            .count(),
    };
    Ok(answer_of("report", report))
}

/// The members banned or kicked from the server: who they invited inherits
/// some of the distrust. Nobody when the sanctions can't be read, as in the
/// bot.
async fn sanctioned(db: &ADb, data_id: &str) -> HashSet<String> {
    let kinds = [
        SanctionType::Ban,
        SanctionType::Softban,
        SanctionType::Kick,
        SanctionType::TempBan,
    ];
    let members: Result<Vec<String>, DbErr> = search!(sanction::Entity =>
        GuildId eq data_id, Kind in (kinds))
    .into_select()
    .select_only()
    .column(sanction::Column::TargetUserId)
    .limit(MOST_SANCTIONS)
    .into_tuple()
    .all(db)
    .await;
    members.unwrap_or_default().into_iter().collect()
}
