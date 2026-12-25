//! `GET /wellbeing/network/pool`: who, in the cells of the network that share,
//! may be entrusted with a case of this one.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};

use super::network_cases::{servers_around, sharing_cells};
use crate::{CLOSED, Cell, people::team};
use base_bot::relay::forward_to_bot;
use base_discord::server_content::server;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_support::{guild_network_member as network, wellbeing_case as case};
use guild_core::access::InGuild;

/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    subject_user_id: Option<String>,
}

/// Someone another cell shares.
struct Referent {
    user_id: String,
    guild_id: String,
    name: Option<String>,
    guild_name: String,
}

#[derive(Serialize)]
pub struct ShownNetworkReferents<'a> {
    pub available: bool,
    pub candidates: Vec<ListedCandidate<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCandidate<'a> {
    pub user_id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub guild_name: &'a str,
    pub active: i64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(about): Query<About>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let home = cell.guild_id();
    let servers = network::Entity::find()
        .filter(network::Column::GuildId.in_subquery(servers_around(home)))
        .count(db);
    let (servers, cells) = tokio::try_join!(servers, sharing_cells(db, home))?;
    let own = cells.iter().find(|config| config.guild_id == home);
    let Some(own) = own.filter(|_| servers >= 2) else {
        let none = json!({ "available": false, "candidates": [] });
        return Ok(Json(none).into_response());
    };

    // Those of this cell already follow the case, and the person it is about
    // never does.
    let Some(ours) = team::members_of(own).await else {
        return Ok(forward_to_bot(request).await);
    };
    let mut left_out: HashSet<String> = ours.into_iter().map(|(id, _)| id).collect();
    left_out.extend(about.subject_user_id.filter(|id| is_discord_id(id)));
    let mut referents: Vec<Referent> = Vec::new();
    for config in cells.iter().filter(|config| config.guild_id != home) {
        // Kept for a moment: a server is asked about once.
        let server = server::server(&config.guild_id).await?;
        // The bot left the server: its cell shares nothing more.
        let Some(server) = &*server else {
            continue;
        };
        let Some(members) = team::members_of(config).await else {
            return Ok(forward_to_bot(request).await);
        };
        let mut found: Vec<Referent> = Vec::new();
        for (user_id, name) in members {
            if left_out.insert(user_id.clone()) {
                found.push(Referent {
                    user_id,
                    guild_id: config.guild_id.clone(),
                    name,
                    guild_name: server.name.clone(),
                });
            }
        }
        name_them(db, &config.guild_id, &mut found).await?;
        referents.extend(found);
    }

    let active = followed(db, &referents).await?;
    let candidates: Vec<_> = referents
        .iter()
        .map(|referent| ListedCandidate {
            user_id: &referent.user_id,
            guild_id: &referent.guild_id,
            name: referent.name.as_deref().unwrap_or(&referent.user_id),
            guild_name: &referent.guild_name,
            active: active.get(&referent.user_id).copied().unwrap_or(0),
        })
        .collect();
    let shown = ShownNetworkReferents {
        available: true,
        candidates,
    };
    Ok(Json(shown).into_response())
}

/// Finds the names that didn't come along with the members of a cell.
async fn name_them(db: &ADb, guild_id: &str, referents: &mut [Referent]) -> Result<(), DbErr> {
    let unnamed: Vec<&str> = referents
        .iter()
        .filter(|referent| referent.name.is_none())
        .map(|referent| referent.user_id.as_str())
        .collect();
    let mut names = identities::of_members(db, guild_id, &unnamed, PICTURE).await?;
    for referent in referents.iter_mut().filter(|one| one.name.is_none()) {
        referent.name = names.remove(&referent.user_id).map(|who| who.name);
    }
    Ok(())
}

/// How many open cases each one already follows for the network.
async fn followed(db: &ADb, referents: &[Referent]) -> Result<HashMap<String, i64>, DbErr> {
    if referents.is_empty() {
        return Ok(HashMap::new());
    }
    let ids = referents.iter().map(|referent| referent.user_id.as_str());
    let counts: Vec<(String, i64)> = case::Entity::find()
        .select_only()
        .column(case::Column::NetworkReferentId)
        .column_as(case::Column::Id.count(), "cases")
        .filter(case::Column::NetworkReferentId.is_in(ids))
        .filter(case::Column::Status.ne(CLOSED))
        .filter(case::Column::DeletedAt.is_null())
        .group_by(case::Column::NetworkReferentId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}
