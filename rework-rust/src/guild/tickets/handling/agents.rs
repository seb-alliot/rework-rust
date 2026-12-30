//! `GET /tickets/agents`: who can be given a ticket, and how many they already
//! have in hand.
use runique::prelude::Serialize;
use std::collections::BTreeSet;

use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::sea_orm::{Condition, QueryTrait};

use crate::enter;
use base_memory::ticket_agents;
use base_web::response::Failure;
use base_writing::{format::strings_in, name_order::place_of};
use entities_servers::guild;
use entities_support::ticket::{self, TicketStatus};
use entities_team::{
    staff_hierarchy as hierarchy, staff_member as staff,
    staff_member_hierarchy_grade as grade_held, staff_role as grade,
};
use guild_core::{access::InGuild, network::data_server_of};

const MOST_AGENTS: usize = 200;

/// The roles that treat tickets: those of the server, and those of each type.
// Bot: ticketRoles.ts, `resolveTicketRoles` for each type.
async fn treating_roles(db: &ADb, guild_id: &str) -> Result<BTreeSet<String>, DbErr> {
    type Settings = (
        Option<String>,
        Option<Vec<String>>,
        Option<Vec<String>>,
        Option<Value>,
    );
    let settings: Option<Settings> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketStaffRoleId,
            guild::Column::TicketStaffRoleIds,
            guild::Column::TicketSupervisorRoleIds,
            guild::Column::TicketTypes,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let (main, staff, supervisors, types) = settings.unwrap_or_default();

    let mut roles: BTreeSet<String> = main
        .into_iter()
        .chain(staff.unwrap_or_default())
        .chain(supervisors.unwrap_or_default())
        .collect();
    let types = types.as_ref().and_then(Value::as_array);
    for kind in types.into_iter().flatten() {
        // A type without an identifier can't be a ticket's.
        let id = kind.get("id").and_then(Value::as_str);
        if id.is_none_or(str::is_empty) {
            continue;
        }
        let main = kind.get("staffRoleId").and_then(Value::as_str);
        let others = ["staffRoleIds", "supervisorRoleIds"]
            .into_iter()
            .filter_map(|list| kind.get(list))
            .flat_map(strings_in);
        roles.extend(main.into_iter().chain(others).map(String::from));
    }
    roles.retain(|role| !role.trim().is_empty());
    Ok(roles)
}

/// Who counts as staff: not those who only belong to a branch that isn't staff,
/// volunteers, members of an association.
// Bot: staffScope.ts, `staffOnly`.
pub(crate) fn is_staff(data_id: &str) -> Condition {
    let branches = |is_staff: bool| {
        hierarchy::Entity::find()
            .select_only()
            .column(hierarchy::Column::Id)
            .filter(hierarchy::Column::IsStaff.eq(is_staff))
            .into_query()
    };
    let outside = grade::Entity::find()
        .select_only()
        .column(grade::Column::Name)
        .filter(grade::Column::GuildId.eq(data_id))
        .filter(grade::Column::HierarchyId.in_subquery(branches(false)))
        .into_query();
    let inside = grade_held::Entity::find()
        .select_only()
        .column(grade_held::Column::StaffMemberId)
        .filter(grade_held::Column::HierarchyId.in_subquery(branches(true)))
        .into_query();
    Condition::any()
        .add(staff::Column::Grade.not_in_subquery(outside))
        .add(staff::Column::Id.in_subquery(inside))
}

async fn staff_ids(db: &ADb, data_id: &str) -> Result<Vec<String>, DbErr> {
    staff::Entity::find()
        .select_only()
        .column(staff::Column::UserId)
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(is_staff(data_id))
        .into_tuple()
        .all(db)
        .await
}

/// How many tickets going on each one has taken.
pub(crate) async fn loads(db: &ADb, data_id: &str) -> Result<HashMap<String, i64>, DbErr> {
    let rows: Vec<(String, i64)> = ticket::Entity::find()
        .select_only()
        .column(ticket::Column::ClaimedById)
        .column_as(ticket::Column::Id.count(), "tickets")
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .filter(ticket::Column::ClaimedById.is_not_null())
        .group_by(ticket::Column::ClaimedById)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

#[derive(Serialize)]
pub struct AgentsAnswer<'a> {
    pub agents: Vec<ListedAgent<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAgent<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub avatar: &'a str,
    pub open_tickets: i64,
}

/// `GET /tickets/agents`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let staff_data_id = data_server_of(db, &member.guild_id, staff::Entity).await;
    let (roles, staff, loads) = tokio::try_join!(
        treating_roles(db, &member.guild_id),
        staff_ids(db, &staff_data_id),
        loads(db, &data_id),
    )?;
    let staff: BTreeSet<String> = staff.into_iter().collect();

    let found = ticket_agents::agents_among(&member.guild_id, &staff, &roles).await?;
    let mut agents: Vec<&ticket_agents::Agent> = found.iter().collect();
    agents.sort_by_cached_key(|agent| place_of(&agent.name));

    let agents: Vec<_> = agents
        .into_iter()
        .take(MOST_AGENTS)
        .map(|agent| ListedAgent {
            id: &agent.id,
            name: &agent.name,
            avatar: &agent.picture,
            open_tickets: loads.get(&agent.id).copied().unwrap_or(0),
        })
        .collect();
    Ok(Json(AgentsAnswer { agents }).into_response())
}
