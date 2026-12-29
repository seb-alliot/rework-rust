//! `GET /absences/superiors`: whom the member signed in may declare an absence
//! to: their tutor, the owner of the server, then the staff of a grade equal
//! to theirs or above (`absenceSuperiors.ts`).
use runique::prelude::Serialize;
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::Query as Statement;

use super::{Doing, calendar::blacklisted, enter};
use base_discord::server_content::server;
use base_discord_people::{identities::avatar_of, present_members::usual_picture};
use base_web::response::Failure;
use base_writing::name_order::place_of;
use entities_team::{
    staff_member as staff, staff_role as grade, testing_period as period,
    testing_period::TestingPeriodStatus,
};
use guild_core::{access::Own, network::data_server};

/// Why someone is offered, the first shown first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reason {
    Tutor,
    Owner,
    Rank,
}

impl Reason {
    fn name(self) -> &'static str {
        match self {
            Self::Tutor => "tutor",
            Self::Owner => "owner",
            Self::Rank => "rank",
        }
    }
}

/// What is read of a member of the staff.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff::Entity")]
struct Colleague {
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    grade: String,
}

pub(super) struct Superior {
    pub(super) user_id: String,
    name: String,
    picture: Option<String>,
    grade: Option<String>,
    reason: Reason,
    /// The place of their grade, 0 the highest.
    rank: i64,
}

/// The owner of the server: identifier, name shown, picture.
type Owner = (String, String, String);

/// `None` when Discord doesn't tell.
async fn owner(guild_id: &str) -> Option<Owner> {
    let known = server::server(guild_id).await.ok()?;
    let owner_id = (*known).as_ref()?.owner_id();
    let member = server::member(guild_id, owner_id).await.ok()?;
    let member = (*member).as_ref()?;
    // The bot asks for no size here.
    let picture = avatar_of(guild_id, member, 128)
        .and_then(|address| Some(address.split_once('?')?.0.to_string()))
        .unwrap_or_else(|| usual_picture(owner_id));
    let name = member.shown_name().to_string();
    Some((owner_id.to_string(), name, picture))
}

/// The tutorings going on: who is tutored, and by whom.
async fn tutorings(db: &ADb, data_id: &str) -> Result<Vec<(String, Option<String>)>, DbErr> {
    // A tutoring is the server's own, the staff the network's: they are found
    // by who is tutored.
    let team = Statement::select()
        .column(staff::Column::Id)
        .from(staff::Entity)
        .and_where(staff::Column::GuildId.eq(data_id))
        .to_owned();
    period::Entity::find()
        .select_only()
        .columns([period::Column::StaffUserId, period::Column::MentorId])
        .filter(period::Column::StaffUserId.in_subquery(team))
        .filter(period::Column::Status.eq(TestingPeriodStatus::Ongoing))
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
pub struct SuperiorsAnswer<'a> {
    pub superiors: Vec<ListedSuperior<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSuperior<'a> {
    pub user_id: &'a str,
    pub display_name: &'a str,
    pub avatar_url: Option<&'a str>,
    pub grade: Option<&'a str>,
    pub reason: &'a str,
}

/// `GET /absences/superiors`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let my_id = member.session.user_id.as_str();
    let superiors = candidates(db, &member.guild_id, &data_id, my_id).await?;
    let superiors = superiors
        .iter()
        .map(|one| ListedSuperior {
            user_id: &one.user_id,
            display_name: &one.name,
            avatar_url: one.picture.as_deref(),
            grade: one.grade.as_deref(),
            reason: one.reason.name(),
        })
        .collect();
    Ok(Json(SuperiorsAnswer { superiors }).into_response())
}

/// Whom the member `my_id` may tell of an absence.
pub(super) async fn candidates(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    my_id: &str,
) -> Result<Vec<Superior>, DbErr> {
    let mine = search!(staff::Entity => GuildId eq data_id, UserId eq my_id)
        .into_select()
        .select_only()
        .columns([staff::Column::Id, staff::Column::Grade])
        .into_tuple::<(String, String)>()
        .one(db);
    let team = staff::Entity::find()
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::SuspendedAt.is_null())
        .filter(staff::Column::Id.not_in_subquery(blacklisted()))
        .into_partial_model::<Colleague>()
        .all(db);
    let grades = search!(grade::Entity => GuildId eq data_id, Enabled eq true)
        .into_select()
        .select_only()
        .columns([grade::Column::Name, grade::Column::SortOrder])
        .into_tuple::<(String, i32)>()
        .all(db);
    let read = async { tokio::try_join!(mine, team, grades, tutorings(db, data_id)) };
    let (read, owner) = tokio::join!(read, owner(guild_id));
    let (mine, team, grades, tutorings) = read?;
    Ok(superiors_of(my_id, mine, team, grades, &tutorings, owner))
}

/// Whom of the `team` the member may tell, the first to offer first. `mine` is
/// their own line in the staff and its grade.
fn superiors_of(
    my_id: &str,
    mine: Option<(String, String)>,
    team: Vec<Colleague>,
    grades: Vec<(String, i32)>,
    tutorings: &[(String, Option<String>)],
    owner: Option<Owner>,
) -> Vec<Superior> {
    let grades: HashMap<String, i32> = grades.into_iter().collect();
    let rank_of = |grade: &str| grades.get(grade).copied().map(i64::from);
    let my_rank = mine.as_ref().and_then(|(_, grade)| rank_of(grade));
    let my_tutors: HashSet<&str> = tutorings
        .iter()
        .filter(|(tutored, _)| mine.as_ref().is_some_and(|(id, _)| id == tutored))
        .filter_map(|(_, tutor)| tutor.as_deref())
        .collect();
    let tutored: HashSet<&str> = tutorings.iter().map(|(id, _)| id.as_str()).collect();
    let owner_id = owner.as_ref().map(|(id, ..)| id.as_str());

    let mut superiors: Vec<Superior> = Vec::new();
    for someone in team.into_iter().filter(|someone| someone.user_id != my_id) {
        let rank = rank_of(&someone.grade);
        let reason = if my_tutors.contains(someone.id.as_str()) {
            Reason::Tutor
        } else if owner_id == Some(someone.user_id.as_str()) {
            Reason::Owner
        } else {
            // Without a grade to compare to, the whole staff is offered.
            let is_below = my_rank.is_some_and(|mine| rank.is_none_or(|theirs| theirs > mine));
            if tutored.contains(someone.id.as_str()) || is_below {
                continue;
            }
            Reason::Rank
        };
        let name = [someone.display_name, someone.username]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| someone.user_id.clone());
        superiors.push(Superior {
            user_id: someone.user_id,
            name,
            picture: someone.avatar_url,
            grade: Some(someone.grade),
            reason,
            rank: rank.unwrap_or(i64::MAX),
        });
    }
    // The owner isn't always written in the staff.
    if let Some((user_id, name, picture)) = owner
        && user_id != my_id
        && !superiors.iter().any(|known| known.user_id == user_id)
    {
        superiors.push(Superior {
            user_id,
            name,
            picture: Some(picture),
            grade: None,
            reason: Reason::Owner,
            rank: -1,
        });
    }
    superiors.sort_by_cached_key(|one| (one.reason, one.rank, place_of(&one.name)));
    superiors
}
