//! `/api/dashboard/guilds/{guild_id}/state`: all the dashboard needs to open a
//! server, with the lists of the moderation and the staff.
mod routes;

pub use routes::routes;

use runique::prelude::*;
use runique::translation::t;

use base_database::data_server::data_server_of;
use base_web::response::json_error;
use entities_sanctions::sanction;
use entities_team::staff_role;
use guild_core::{access::InGuild, not_found};
use guild_moderation::{
    given_sanctions::sanctions, regulation, repeat_offences::tables, written_reports::reports,
};
use guild_staff as staff;
use guild_state::{self as light_state, ModuleLists, State};

#[derive(Deserialize)]
pub struct StateQuery {
    /// `overview`: without the lists the home page doesn't show.
    scope: Option<String>,
}

pub async fn state(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<StateQuery>,
) -> Response {
    let overview = asked.scope.as_deref() == Some("overview");
    match read(&engine.db, &member, overview).await {
        Ok(Some(state)) => state,
        Ok(None) => not_found(),
        Err(cause) => {
            tracing::error!(error = %cause, guild_id = member.guild_id, "état du serveur illisible");
            json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &t("api.state_unreadable"),
            )
        }
    }
}

async fn read(db: &ADb, member: &InGuild, overview: bool) -> Result<Option<Response>, DbErr> {
    if overview {
        let state = light_state::overview(db, member).await?;
        return Ok(state.map(|state| Json(state).into_response()));
    }
    let guild_id = member.guild_id.as_str();
    let lists = |moderator_role, data_id| read_lists(db, guild_id, moderator_role, data_id);
    let write = |state: &State<_, _>| Json(state).into_response();
    Box::pin(light_state::build(db, member, false, lists, write)).await
}

/// The lists of the moderation, as the dashboard reads them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moderation<Sanction, Report, Table> {
    sanctions: Vec<Sanction>,
    sanction_reports: Vec<Report>,
    sanction_tables: Vec<Table>,
}

async fn read_lists(
    db: &ADb,
    guild_id: &str,
    moderator_role: Option<String>,
    data_id: String,
) -> Result<ModuleLists<impl Serialize, impl Serialize>, DbErr> {
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let staff_data_id = data_server_of(db, guild_id, staff_role::Entity).await;
    let (sanctions, sanction_reports, regulation, sanction_tables, staff_roles) = tokio::try_join!(
        sanctions::latest(db, &sanction_data_id),
        reports::latest(db, &sanction_data_id),
        regulation::articles(db, &data_id),
        tables::all_tables(db, &sanction_data_id),
        staff::dashboard_roles(db, moderator_role, &staff_data_id),
    )?;
    Ok(ModuleLists {
        sanctions_count: sanctions.len(),
        moderation: Moderation {
            sanctions,
            sanction_reports,
            sanction_tables,
        },
        regulation,
        staff_roles,
    })
}
