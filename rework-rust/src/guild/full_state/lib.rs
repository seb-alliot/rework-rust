//! `/api/dashboard/guilds/{guild_id}/state`: all the dashboard needs to open a
//! server, with the lists of the moderation and the staff.
mod routes;

pub use routes::routes;

use runique::prelude::serde_json::{Value, json};
use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};

use base::common::web::response::json_error;
use entities_servers::guild;
use guild_core::{access::InGuild, not_found};
use guild_moderation::{
    given_sanctions::sanctions, regulation, repeat_offences::tables, written_reports::reports,
};
use guild_staff as staff;
use guild_state::{self as light_state, ModuleLists};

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
        Ok(Some(state)) => Json(state).into_response(),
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

async fn read(db: &ADb, member: &InGuild, overview: bool) -> Result<Option<Value>, DbErr> {
    if overview {
        return light_state::overview(db, member).await;
    }
    let lists = |guild, data_id| read_lists(db, guild, data_id);
    Box::pin(light_state::build(db, member, false, lists)).await
}

async fn read_lists(db: &ADb, guild: guild::Model, data_id: String) -> Result<ModuleLists, DbErr> {
    let (sanctions, reports, articles, tables, staff_roles) = tokio::try_join!(
        sanctions::latest(db, &data_id),
        reports::latest(db, &data_id),
        regulation::articles(db, &data_id),
        tables::all_tables(db, &data_id),
        staff::dashboard_roles(db, &guild, &data_id),
    )?;
    Ok(ModuleLists {
        sanctions: as_json(&sanctions),
        reports: as_json(&reports),
        regulation: as_json(&articles),
        sanction_tables: as_json(&tables),
        staff_roles,
    })
}

fn as_json(rows: &[impl Serialize]) -> Vec<Value> {
    rows.iter().map(|row| json!(row)).collect()
}
