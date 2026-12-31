//! `GET /wellbeing/customization/sources`: the cells of the network whose words can be
//! copied: names and counts, never a case.
use runique::prelude::*;

use super::customization::{Counts, Customization};
use crate::{Cell, cases::network::network_cases::sharing_cells};
use base_discord::server_content::server;
use base_web::response::Failure;
use guild_core::access::InGuild;

/// `GET /wellbeing/customization/sources`.
pub async fn read_sources(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let mut sources = Vec::new();
    for config in sharing_cells(&engine.db, cell.guild_id()).await? {
        if config.guild_id == cell.guild_id() {
            continue;
        }
        let counts = Customization::of(Some(&config)).counts();
        // Its name only helps to choose.
        let server = server::server(&config.guild_id).await.ok();
        let name = server.as_deref().and_then(Option::as_ref);
        sources.push(Source {
            guild_name: name.map_or_else(|| config.guild_id.clone(), |server| server.name.clone()),
            guild_id: config.guild_id,
            counts,
        });
    }
    Ok(Json(SourcesAnswer { sources }).into_response())
}

#[derive(Serialize)]
struct SourcesAnswer {
    sources: Vec<Source>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    guild_name: String,
    guild_id: String,
    counts: Counts,
}
