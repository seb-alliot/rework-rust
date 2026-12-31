//! The clans and their members as they are now: how active each one is, and who
//! can't leave.
use runique::prelude::*;

use super::{
    Asked,
    activity::{Activity, Basis, measure},
    departures::{Candidate, Stays},
    records::{in_open_bets, points_of, seasons},
};
use crate::seasons::SeasonState;
use base_database::server_part::ServerPart;
use base_discord::server_content::server::{Member, ask_members, read_again};
use base_discord_people::{identities::avatar_of, present_members::usual_picture};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_community_life::clan;
use guild_progression::clans::main_accounts;

/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

pub struct Clan {
    pub id: String,
    pub name: String,
    pub role_id: String,
    leader_role_id: Option<String>,
    pub members: usize,
}

/// A member as the page shows them.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMember {
    pub key: String,
    pub user_ids: Vec<String>,
    pub display_name: String,
    pub avatar_url: String,
    pub clan_id: String,
    pub basis: Basis,
    pub points: i64,
    pub presence_days: i64,
    pub rate: f64,
}

pub struct Snapshot {
    pub season: i32,
    /// The season whose points judge the members; none during the first one.
    pub reference_season: Option<i32>,
    pub clans: Vec<Clan>,
    pub candidates: Vec<Candidate>,
    /// Each candidate as the page shows them, in the same order.
    pub shown: Vec<ShownMember>,
}

/// The accounts of one member, and the clans they are in.
#[derive(Default)]
struct Accounts<'a> {
    members: Vec<&'a Member>,
    clan_ids: Vec<&'a str>,
    is_in_several: bool,
    is_leader: bool,
}

impl Accounts<'_> {
    /// Why the member stays where they are, if anything keeps them.
    fn stay(
        &self,
        key: &str,
        is_betting: bool,
        activity: &Activity,
        asked: &Asked,
    ) -> Option<Stays> {
        let is_above = |most: i64| activity.points > most;
        if self.is_in_several {
            Some(Stays::MultiClan)
        } else if self.clan_ids.len() > 1 {
            Some(Stays::SplitAccounts)
        } else if self.is_leader {
            Some(Stays::Leader)
        } else if is_betting {
            Some(Stays::OpenBet)
        } else if asked.excluded_keys.iter().any(|excluded| excluded == key) {
            Some(Stays::Excluded)
        } else if asked.protect_above.is_some_and(is_above) {
            Some(Stays::Protected)
        } else {
            None
        }
    }
}

async fn clans_of(db: &ADb, data_id: &str) -> Result<Vec<Clan>, DbErr> {
    let clans = search!(clan::Entity => GuildId eq data_id, asc CreatedAt)
        .all(db)
        .await?;
    let clans = clans.into_iter().map(|clan| Clan {
        id: clan.id,
        name: clan.name,
        role_id: clan.role_id,
        leader_role_id: clan.leader_role_id,
        members: 0,
    });
    Ok(clans.collect())
}

pub async fn read(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    asked: &Asked,
) -> Result<Snapshot, Failure> {
    let failed = |key: &str| Failure::because(StatusCode::INTERNAL_SERVER_ERROR, key);
    let state = SeasonState::of_server(db, guild_id).await?;
    let state = state.ok_or_else(|| Failure::wrong("api.server_not_found"))?;
    let mut clans = clans_of(db, data_id).await?;
    if clans.len() < 2 {
        return Err(Failure::wrong("api.clan_rebalance_needs_two"));
    }
    let server = read_again(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let server = server.ok_or_else(|| failed("api.clan_server_not_on_discord"))?;
    let members = ask_members(guild_id)
        .await
        .map_err(|_| failed("api.clan_members_unreadable"))?;
    // Without its role a clan can neither give nor take.
    clans.retain(|clan| server.roles.iter().any(|role| role.id == clan.role_id));

    let season = state.current_clan_season;
    let (current, previous) = seasons(db, data_id, &state).await?;
    let reference_season = previous.map(|_| season - 1);
    let previous_points = async {
        match reference_season {
            Some(season) => points_of(db, data_id, season).await,
            None => Ok(HashMap::new()),
        }
    };
    let user_ids: Vec<&str> = members.iter().map(Member::id).collect();
    let (mains, points, previous_points, in_bets) = tokio::try_join!(
        main_accounts(db, data_id, &user_ids),
        points_of(db, data_id, season),
        previous_points,
        in_open_bets(db, data_id),
    )?;

    let mut sizes = vec![0_usize; clans.len()];
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut everyone: Vec<(&str, Accounts)> = Vec::new();
    for member in members.iter().filter(|member| !member.user.bot) {
        let held = clans.iter().enumerate();
        let held: Vec<_> = held
            .filter(|(_, clan)| member.has_role(&clan.role_id))
            .collect();
        if held.is_empty() {
            continue;
        }
        let key = mains.get(member.id()).map_or(member.id(), String::as_str);
        let place = *places.entry(key).or_insert_with(|| {
            everyone.push((key, Accounts::default()));
            everyone.len() - 1
        });
        let (_, accounts) = &mut everyone[place];
        accounts.members.push(member);
        accounts.is_in_several |= held.len() > 1;
        for (index, clan) in held {
            sizes[index] += 1;
            if !accounts.clan_ids.contains(&clan.id.as_str()) {
                accounts.clan_ids.push(&clan.id);
            }
            let leads = clan.leader_role_id.as_deref();
            accounts.is_leader |= leads.is_some_and(|role_id| member.has_role(role_id));
        }
    }

    let mut candidates = Vec::with_capacity(everyone.len());
    let mut shown = Vec::with_capacity(everyone.len());
    for (key, accounts) in &everyone {
        let user_ids: Vec<String> = accounts
            .members
            .iter()
            .map(|member| member.id().to_string())
            .collect();
        // A line older than the link may still be under another account.
        let ids: HashSet<&str> = std::iter::once(*key)
            .chain(user_ids.iter().map(String::as_str))
            .collect();
        let sum = |points: &HashMap<String, i64>| {
            let points = ids.iter().filter_map(|id| points.get(*id));
            Iterator::sum::<i64>(points)
        };
        // The first account to come counts: a later one doesn't make a newcomer.
        let joined = accounts.members.iter();
        let joined_at = joined
            .filter_map(|member| date_in(member.joined_at.as_deref()?))
            .min();
        let activity = measure(
            joined_at,
            previous.map(|window| (window, sum(&previous_points))),
            (current, sum(&points)),
        );
        let is_betting = ids.iter().any(|id| in_bets.contains(*id));
        let stays = accounts.stay(key, is_betting, &activity, asked);
        let (Some(clan_id), Some(first)) = (accounts.clan_ids.first(), accounts.members.first())
        else {
            continue;
        };
        let main = accounts.members.iter().find(|member| member.id() == *key);
        let main = main.unwrap_or(first);
        shown.push(ShownMember {
            key: (*key).to_string(),
            user_ids: user_ids.clone(),
            display_name: main.shown_name().to_string(),
            avatar_url: avatar_of(guild_id, main, PICTURE)
                .unwrap_or_else(|| usual_picture(main.id())),
            clan_id: (*clan_id).to_string(),
            basis: activity.basis,
            points: activity.points,
            presence_days: activity.days.floor() as i64,
            rate: (activity.rate * 100.0).round() / 100.0,
        });
        candidates.push(Candidate {
            key: (*key).to_string(),
            user_ids,
            clan_id: (*clan_id).to_string(),
            activity,
            stays,
        });
    }
    for (clan, size) in clans.iter_mut().zip(sizes) {
        clan.members = size;
    }
    Ok(Snapshot {
        season,
        reference_season,
        clans,
        candidates,
        shown,
    })
}
