//! Who solved each challenge of a flag hunt.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{JoinType, QueryTrait, RelationDef};

use super::name_of;
use base_writing::format::iso_date;
use entities_community_life::{
    event_ctf_challenge as challenge, event_ctf_solve as solve, event_participant as participant,
};

#[derive(Serialize)]
pub(super) struct FlagHunt {
    #[serde(rename = "type")]
    kind: &'static str,
    challenges: Vec<SolvedChallenge>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SolvedChallenge {
    id: String,
    title: String,
    points: i32,
    xp_reward: i32,
    role_id_reward: Option<String>,
    solve_count: usize,
    solves: Vec<Solved>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Solved {
    username: String,
    user_id: String,
    solved_at: String,
}

/// Each challenge with those who solved it.
pub(super) async fn of_flag_hunt(db: &ADb, event_id: &str) -> Result<FlagHunt, DbErr> {
    type Challenge = (String, String, i32, i32, Option<String>);
    type Solve = (
        String,
        NaiveDateTime,
        String,
        Option<String>,
        Option<String>,
    );
    let of_event = || challenge::Entity::find().filter(challenge::Column::EventId.eq(event_id));
    let challenges = of_event()
        .select_only()
        .columns([
            challenge::Column::Id,
            challenge::Column::Title,
            challenge::Column::Points,
            challenge::Column::XpReward,
            challenge::Column::RoleIdReward,
        ])
        .order_by_asc(challenge::Column::SortOrder)
        .into_tuple::<Challenge>()
        .all(db);
    let ids = of_event().select_only().column(challenge::Column::Id);
    let by: RelationDef = solve::Entity::belongs_to(participant::Entity)
        .from(solve::Column::ParticipantId)
        .to(participant::Column::Id)
        .into();
    let solves = solve::Entity::find()
        .select_only()
        .columns([solve::Column::ChallengeId, solve::Column::SolvedAt])
        .columns([
            participant::Column::UserId,
            participant::Column::UserTag,
            participant::Column::Username,
        ])
        .join(JoinType::InnerJoin, by)
        .filter(solve::Column::ChallengeId.in_subquery(ids.into_query()))
        .order_by_asc(solve::Column::SolvedAt)
        .into_tuple::<Solve>()
        .all(db);
    let (challenges, solves) = tokio::try_join!(challenges, solves)?;

    let mut solved_by: HashMap<String, Vec<Solved>> = HashMap::new();
    for (challenge_id, solved_at, user_id, tag, username) in solves {
        let solved = Solved {
            username: name_of(&user_id, tag.as_deref(), username.as_deref()).to_string(),
            user_id,
            solved_at: iso_date(&solved_at),
        };
        solved_by.entry(challenge_id).or_default().push(solved);
    }
    let challenges = challenges
        .into_iter()
        .map(|(id, title, points, xp_reward, role_id_reward)| {
            let solves = solved_by.remove(&id).unwrap_or_default();
            SolvedChallenge {
                id,
                title,
                points,
                xp_reward,
                role_id_reward,
                solve_count: solves.len(),
                solves,
            }
        })
        .collect();
    Ok(FlagHunt {
        kind: "CTF",
        challenges,
    })
}
