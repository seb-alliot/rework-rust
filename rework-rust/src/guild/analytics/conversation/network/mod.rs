//! `GET /analytics/conversation/network`: who talks with whom over the
//! period. The groups it draws, the members between them, the pairs who talk
//! the most, and those nobody answers.
mod answers;
mod links;

pub use answers::{Isolated, ShownBridge, ShownGroup, ShownNetwork, ShownPair, Totals, Who};

use std::cmp::Reverse;

use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    Asked, enter_paid_analysis, identities_of, kept_if, kept_or_read,
    reading::{periods::Range, scope::Scope},
    share,
};
use base_discord_people::identities::Identity;
use base_web::response::Failure;
use entities_measures::{member_daily_stat as stat, member_interaction_daily_stat as interaction};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use links::{Links, SMALLEST_GROUP, Told};

const KEPT_SECONDS: u64 = 600;
/// The members who wrote the most, among whom the isolated ones are looked for.
const MOST_ACTIVE: u64 = 2000;
const GROUPS_SHOWN: usize = 12;
const LEADERS_SHOWN: usize = 5;
const BRIDGES_SHOWN: usize = 15;
const PAIRS_SHOWN: usize = 15;
const ISOLATED_SHOWN: usize = 30;

/// `GET /analytics/conversation/network`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:conversation:network:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (told, active) = tokio::try_join!(
            told(db, guild_id, &range, &scope),
            most_active(db, guild_id, &range, &scope),
        )?;
        let mut network = Links::of(told);
        let groups = network.groups();
        let bridges = network.bridges(&groups);
        let strengths = network.strengths();

        let mut kept: Vec<(usize, Vec<usize>)> = groups
            .into_iter()
            .filter(|(_, members)| members.len() >= SMALLEST_GROUP)
            .collect();
        kept.sort_by_key(|(group, members)| (Reverse(members.len()), *group));
        kept.truncate(GROUPS_SHOWN);
        for (_, members) in &mut kept {
            members.sort_by_key(|member| Reverse(strengths[*member]));
        }
        let mut weight_inside: HashMap<usize, i64> = HashMap::new();
        for link in &network.links {
            let group = network.group_of[link.a];
            if group == network.group_of[link.b] {
                *weight_inside.entry(group).or_default() += link.weight;
            }
        }
        network.links.sort_by_key(|link| Reverse(link.weight));

        let bots = bots_among(db, guild_id, &active).await?;
        let alone: Vec<&(String, i64)> = active
            .iter()
            .filter(|(id, _)| network.members.binary_search(id).is_err() && !bots.contains(id))
            .collect();

        let id_of = |place: usize| network.members[place].as_str();
        let mut ids: HashSet<&str> = HashSet::new();
        ids.extend(
            kept.iter()
                .flat_map(|(_, members)| members.iter().take(LEADERS_SHOWN))
                .map(|place| id_of(*place)),
        );
        let shown_bridges = || bridges.iter().take(BRIDGES_SHOWN);
        ids.extend(shown_bridges().map(|bridge| id_of(bridge.member)));
        let shown_pairs = || network.links.iter().take(PAIRS_SHOWN);
        ids.extend(shown_pairs().flat_map(|link| [id_of(link.a), id_of(link.b)]));
        let shown_alone = || alone.iter().take(ISOLATED_SHOWN);
        ids.extend(shown_alone().map(|(id, _)| id.as_str()));
        let ids: Vec<&str> = ids.into_iter().collect();
        let known = identities_of(db, guild_id, &ids).await?;

        let mutual = network.links.iter().filter(|link| link.is_mutual()).count();
        let shown = ShownNetwork {
            range: range.shown(),
            channel_ignored: scope.is_by_channel(),
            totals: Totals {
                members: network.members.len(),
                links: network.links.len(),
                replies: network.links.iter().map(|link| link.replies).sum(),
                mentions: network.links.iter().map(|link| link.mentions).sum(),
                reciprocity: share(mutual as i64, network.links.len() as i64),
                active_members: active.len(),
                isolated_count: alone.len(),
            },
            groups: kept
                .iter()
                .map(|(group, members)| ShownGroup {
                    id: id_of(*group),
                    size: members.len(),
                    internal_weight: weight_inside.get(group).copied().unwrap_or(0),
                    leaders: members
                        .iter()
                        .take(LEADERS_SHOWN)
                        .map(|place| who(&known, id_of(*place)))
                        .collect(),
                })
                .collect(),
            bridges: shown_bridges()
                .map(|bridge| ShownBridge {
                    who: who(&known, id_of(bridge.member)),
                    groups: bridge.groups,
                    outside_weight: bridge.outside,
                })
                .collect(),
            pairs: shown_pairs()
                .map(|link| ShownPair {
                    a: who(&known, id_of(link.a)),
                    b: who(&known, id_of(link.b)),
                    replies: link.replies,
                    mentions: link.mentions,
                    reciprocal: link.is_mutual(),
                })
                .collect(),
            isolated: shown_alone()
                .map(|(id, messages)| Isolated {
                    who: who(&known, id),
                    messages: *messages,
                })
                .collect(),
        };
        kept_if(&shown, scope.is_certain)
    })
    .await
}

fn who<'a>(known: &'a HashMap<String, Identity>, user_id: &'a str) -> Who<'a> {
    let identity = known.get(user_id);
    Who {
        user_id,
        name: identity.map(|identity| identity.name.as_str()),
        avatar_url: identity.and_then(|identity| identity.avatar_url.as_deref()),
    }
}

/// Who answered and mentioned whom, both of them members kept.
async fn told(db: &ADb, guild_id: &str, range: &Range, scope: &Scope) -> Result<Vec<Told>, DbErr> {
    let (first, last) = range.keys();
    interaction::Entity::find()
        .select_only()
        .columns([
            interaction::Column::UserId,
            interaction::Column::TargetUserId,
        ])
        .column_as(interaction::Column::Replies.sum(), "answers")
        .column_as(interaction::Column::Mentions.sum(), "mentioned")
        .filter(interaction::Column::GuildId.eq(guild_id))
        .filter(interaction::Column::DateKey.gte(first))
        .filter(interaction::Column::DateKey.lte(last))
        .filter(scope.of_members(Expr::col(interaction::Column::UserId)))
        .filter(scope.of_members(Expr::col(interaction::Column::TargetUserId)))
        .group_by(interaction::Column::UserId)
        .group_by(interaction::Column::TargetUserId)
        .into_tuple()
        .all(db)
        .await
}

async fn most_active(
    db: &ADb,
    guild_id: &str,
    range: &Range,
    scope: &Scope,
) -> Result<Vec<(String, i64)>, DbErr> {
    let (first, last) = range.keys();
    stat::Entity::find()
        .select_only()
        .column(stat::Column::UserId)
        .column_as(stat::Column::MessagesCount.sum(), "written")
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(stat::Column::DateKey.gte(first))
        .filter(stat::Column::DateKey.lte(last))
        .filter(stat::Column::MessagesCount.gt(0))
        .filter(scope.of_members(Expr::col(stat::Column::UserId)))
        .group_by(stat::Column::UserId)
        .order_by_desc(stat::Column::MessagesCount.sum())
        .limit(MOST_ACTIVE)
        .into_tuple()
        .all(db)
        .await
}

/// The bots among the active members: nobody is expected to answer them.
async fn bots_among(
    db: &ADb,
    guild_id: &str,
    active: &[(String, i64)],
) -> Result<HashSet<String>, DbErr> {
    if active.is_empty() {
        return Ok(HashSet::new());
    }
    let ids: Vec<&str> = active.iter().map(|(id, _)| id.as_str()).collect();
    let bots: Vec<String> = search!(profile::Entity =>
        GuildId eq data_server(db, guild_id).await, IsBot eq true, UserId in (ids))
    .into_select()
    .select_only()
    .column(profile::Column::UserId)
    .into_tuple()
    .all(db)
    .await?;
    Ok(bots.into_iter().collect())
}
