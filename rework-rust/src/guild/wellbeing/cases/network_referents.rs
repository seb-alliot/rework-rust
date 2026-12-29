//! `GET /wellbeing/network/pool`: who, in the cells of the network that share,
//! may be entrusted with a case of this one.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use super::network_cases::{servers_around, sharing_cells};
use crate::{CLOSED, Cell, people::team};
use base_discord::{DiscordError, server_content::server};
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_support::{
    guild_network_member as network, wellbeing_case as case, wellbeing_config as config,
};
use guild_core::access::InGuild;

/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    subject_user_id: Option<String>,
}

/// Someone another cell shares.
pub(super) struct Referent {
    user_id: String,
    guild_id: String,
    name: Option<String>,
    guild_name: String,
}

impl Referent {
    /// Whether they are `user_id`, shared by the cell of `guild_id`.
    pub(super) fn is(&self, user_id: &str, guild_id: &str) -> bool {
        self.user_id == user_id && self.guild_id == guild_id
    }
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
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    // The person the case is about never follows it.
    let subject = about.subject_user_id.filter(|id| is_discord_id(id));
    let Some(shared) = pool(db, &cell, subject).await? else {
        let none = json!({ "available": false, "candidates": [] });
        return Ok(Json(none).into_response());
    };
    let referents = named(db, shared).await?;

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

/// Who the other cells of the network share with this one, `left_out` aside, those of a
/// server together; `None` when this cell doesn't share.
// Bot: wellbeingNetworkPolicy.ts, `networkPoolCandidates`.
pub(super) async fn pool(
    db: &ADb,
    cell: &Cell,
    left_out: Option<String>,
) -> Result<Option<Vec<Referent>>, Failure> {
    let home = cell.guild_id();
    let servers = network::Entity::find()
        .filter(network::Column::GuildId.in_subquery(servers_around(home)))
        .count(db);
    let (servers, cells) = tokio::try_join!(servers, sharing_cells(db, home))?;
    let own = cells.iter().find(|config| config.guild_id == home);
    let Some(own) = own.filter(|_| servers >= 2) else {
        return Ok(None);
    };

    // Those of this cell already follow the case.
    let ours = team::members_of(own).await?;
    let mut left_out: HashSet<String> = left_out.into_iter().collect();
    left_out.extend(ours.into_iter().map(|(id, _)| id));
    let others: Vec<config::Model> = cells
        .into_iter()
        .filter(|config| config.guild_id != home)
        .collect();
    let mut shared = Vec::new();
    // Read together, looked at in the order of the cells: someone two of them
    // share comes from the first.
    for answer in in_order(others.into_iter().map(members_shared)).await {
        let Some((guild_id, guild_name, members)) = answer? else {
            continue;
        };
        for (user_id, name) in members {
            if left_out.insert(user_id.clone()) {
                shared.push(Referent {
                    user_id,
                    guild_id: guild_id.clone(),
                    name,
                    guild_name: guild_name.clone(),
                });
            }
        }
    }
    Ok(Some(shared))
}

/// The answers of `questions`, asked together, in the order of the questions.
async fn in_order<T: Send + 'static>(
    questions: impl Iterator<Item = impl Future<Output = T> + Send + 'static>,
) -> Vec<T> {
    let questions: Vec<_> = questions.map(tokio::spawn).collect();
    let mut answers = Vec::with_capacity(questions.len());
    for question in questions {
        match question.await {
            Ok(answer) => answers.push(answer),
            // A question that panics takes the request down, as without a task.
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    }
    answers
}

/// A server, its name, and the members of its cell.
type Shared = (String, String, team::Members);

/// What the cell of `config` shares; `None` when the bot left the server: its
/// cell shares nothing more.
async fn members_shared(config: config::Model) -> Result<Option<Shared>, DiscordError> {
    // Kept for a moment: a server is asked about once.
    let server = server::server(&config.guild_id).await?;
    let Some(server) = &*server else {
        return Ok(None);
    };
    let members = team::members_of(&config).await?;
    Ok(Some((config.guild_id, server.name.clone(), members)))
}

/// `referents` with the names that didn't come along with the members of their cell, the
/// servers asked about together.
async fn named(db: &ADb, mut referents: Vec<Referent>) -> Result<Vec<Referent>, Failure> {
    let mut unnamed: HashMap<String, Vec<String>> = HashMap::new();
    for referent in referents.iter().filter(|one| one.name.is_none()) {
        let of_server = unnamed.entry(referent.guild_id.clone()).or_default();
        of_server.push(referent.user_id.clone());
    }
    let names = unnamed
        .into_iter()
        .map(|(guild_id, user_ids)| names_in(db.clone(), guild_id, user_ids));
    let names: HashMap<String, Names> = in_order(names)
        .await
        .into_iter()
        .collect::<Result<_, DbErr>>()?;
    for referent in referents.iter_mut().filter(|one| one.name.is_none()) {
        let of_server = names.get(&referent.guild_id);
        let who = of_server.and_then(|names| names.get(&referent.user_id));
        referent.name = who.map(|who| who.name.clone());
    }
    Ok(referents)
}

type Names = HashMap<String, identities::Identity>;

/// The server, and how its members `user_ids` are called there.
async fn names_in(
    db: ADb,
    guild_id: String,
    user_ids: Vec<String>,
) -> Result<(String, Names), DbErr> {
    let user_ids: Vec<&str> = user_ids.iter().map(String::as_str).collect();
    let names = identities::of_members(&db, &guild_id, &user_ids, PICTURE).await?;
    Ok((guild_id, names))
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
