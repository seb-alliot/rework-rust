//! `/api/dashboard/guilds/{guild_id}/meetings`: the meetings of the staff.
//!
//! Planning, changing and canceling a meeting stay with the bot: it keeps
//! the Discord event and the announcement in step.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use base_web::response::Failure;
use entities_team::{staff_meeting as meeting, staff_meeting_presence as presence, staff_member};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
    staff_rows::{Meeting, Presence},
};
use guild_tutoring::by_owner;

/// The module, and its section.
const MEETINGS: &str = "meetings";

#[derive(Serialize)]
pub struct MeetingsAnswer<'a> {
    pub meetings: Vec<MeetingInFull<'a>>,
}

#[derive(Serialize)]
pub struct MeetingInFull<'a> {
    #[serde(flatten)]
    meeting: Meeting<'a>,
    presences: Vec<PresenceOfMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PresenceOfMember<'a> {
    #[serde(flatten)]
    presence: Presence<'a>,
    staff_member: Option<&'a Answering>,
}

/// `GET /meetings`: the meetings of the staff, the latest first, with who
/// answered each.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, MEETINGS).await?.rights(MEETINGS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(MEETINGS));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let meetings = meeting::Entity::find()
        .filter(meeting::Column::GuildId.eq(data_id))
        .order_by_desc(meeting::Column::ScheduledAt)
        .all(db)
        .await?;
    if meetings.is_empty() {
        return Ok(Json(json!({ "meetings": [] })).into_response());
    }
    let presences = presence::Entity::find()
        .filter(
            presence::Column::MeetingId.is_in(meetings.iter().map(|meeting| meeting.id.as_str())),
        )
        .all(db)
        .await?;
    let answering: HashSet<&str> = presences
        .iter()
        .map(|presence| presence.staff_user_id.as_str())
        .collect();
    let staff: Vec<Answering> = if answering.is_empty() {
        Vec::new()
    } else {
        staff_member::Entity::find()
            .filter(staff_member::Column::Id.is_in(answering))
            .into_partial_model()
            .all(db)
            .await?
    };
    let staff: HashMap<&str, &Answering> = staff
        .iter()
        .map(|member| (member.id.as_str(), member))
        .collect();

    let mut presences = by_owner(&presences, |presence| &presence.meeting_id);
    let meetings = meetings
        .iter()
        .map(|meeting| {
            let answers = presences.remove(meeting.id.as_str()).unwrap_or_default();
            MeetingInFull {
                meeting: meeting.into(),
                presences: answers
                    .into_iter()
                    .map(|presence| PresenceOfMember {
                        presence: presence.into(),
                        staff_member: staff.get(presence.staff_user_id.as_str()).copied(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(MeetingsAnswer { meetings }).into_response())
}

/// What a meeting tells of each member who answered.
#[derive(DerivePartialModel, Serialize)]
#[sea_orm(entity = "staff_member::Entity")]
#[serde(rename_all = "camelCase")]
struct Answering {
    #[serde(skip_serializing)]
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}
