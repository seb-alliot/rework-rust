//! The members found, with their rank in their clan.
use runique::prelude::*;

use super::Search;
use crate::public_page::{answers::Participant, people::People};
use entities_community_life::clan_member_contribution as contribution;
use guild_progression::clans::WHOLE_CLAN;

const MOST_PARTICIPANTS: u64 = 40;
const MOST_POINTLESS: usize = 10;

/// How many members of its clan are ahead of each line: the points a clan was
/// given as a whole take no place.
async fn ranks(
    search: &Search<'_>,
    lines: &[contribution::Model],
) -> Result<HashMap<String, u64>, DbErr> {
    let clan_ids: HashSet<&str> = lines.iter().map(|line| line.clan_id.as_str()).collect();
    let Some(least) = lines.iter().map(|line| line.xp).min() else {
        return Ok(HashMap::new());
    };
    let ahead: Vec<(String, i32, i64)> = search!(contribution::Entity =>
        GuildId eq search.data_id, Season eq search.season, ClanId in (clan_ids),
        Xp gt least, UserId ne WHOLE_CLAN)
    .into_select()
    .select_only()
    .columns([contribution::Column::ClanId, contribution::Column::Xp])
    .column_as(contribution::Column::Id.count(), "members")
    .group_by(contribution::Column::ClanId)
    .group_by(contribution::Column::Xp)
    .into_tuple()
    .all(search.db)
    .await?;
    let ranks = lines.iter().map(|line| {
        let ahead = ahead.iter();
        let ahead = ahead.filter(|(clan_id, xp, _)| *clan_id == line.clan_id && *xp > line.xp);
        let ahead: i64 = ahead.map(|(.., members)| *members).sum();
        (line.id.clone(), u64::try_from(ahead).unwrap_or(0) + 1)
    });
    Ok(ranks.collect())
}

/// The members found, best first, then those of a clan who haven't scored:
/// leaving them out would read as if nobody was found.
pub(super) async fn participants(
    search: &Search<'_>,
) -> Result<(Vec<Participant>, HashMap<String, i64>), DbErr> {
    let user_ids = search.user_ids();
    if user_ids.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }
    let found = || {
        search!(contribution::Entity => GuildId eq search.data_id, Season eq search.season,
            UserId in (user_ids))
    };
    let counts = found()
        .into_select()
        .select_only()
        .column(contribution::Column::ClanId)
        .column_as(contribution::Column::Id.count(), "members")
        .group_by(contribution::Column::ClanId)
        .into_tuple::<(String, i64)>()
        .all(search.db);
    let (lines, counts) = tokio::try_join!(
        found()
            .order_by_desc(contribution::Column::Xp)
            .limit(MOST_PARTICIPANTS)
            .all(search.db),
        counts,
    )?;
    let scored: HashSet<&str> = lines.iter().map(|line| line.user_id.as_str()).collect();
    let pointless: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|user_id| !scored.contains(user_id) && *user_id != WHOLE_CLAN)
        .take(MOST_POINTLESS)
        .collect();
    let named = scored.iter().chain(&pointless).copied();
    let (ranks, people) = tokio::try_join!(
        ranks(search, &lines),
        People::read(search.db, search.guild_id, named),
    )?;
    let clans = &search.clans;
    let mut participants: Vec<Participant> = lines
        .iter()
        .map(|line| Participant {
            user_id: line.user_id.clone(),
            clan_id: line.clan_id.clone(),
            clan_name: clans.name_of(&line.clan_id),
            clan_color: clans.color_of(&line.clan_id),
            rank: ranks.get(&line.id).copied(),
            xp: line.xp,
            face: people.face(&line.user_id),
        })
        .collect();
    participants.extend(pointless.iter().filter_map(|user_id| {
        let clan = clans.of_member(search.member(user_id)?)?;
        Some(Participant {
            user_id: (*user_id).to_string(),
            clan_id: clan.id.clone(),
            clan_name: Some(clan.name.clone()),
            clan_color: clans.color_of_role(&clan.role_id),
            rank: None,
            xp: 0,
            face: people.face(user_id),
        })
    }));
    Ok((participants, counts.into_iter().collect()))
}
