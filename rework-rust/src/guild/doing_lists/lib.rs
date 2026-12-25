//! `/api/dashboard/guilds/{guild_id}/doing-lists`: the boards the staff follows
//! its work on. Each list has steps, cards in them, and modules it is linked
//! to, whose elements can be pinned there as cards.
//!
//! Whoever sees the section reads them. Working on the cards and the steps is
//! moderating the section: it is the staff's tool, not a setting. Removing a
//! whole list takes the right to delete.
mod card_search;
pub mod card_thread;
pub mod cards;
pub mod formulaires;
mod list_changes;
mod new_list;
pub mod planning_tasks;
mod rights;
mod routes;
mod sent;
mod shown;
pub mod steps;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use self::sent::MODULES;
use base::common::web::response::Failure;
use entities_team::{
    doing_list as list, doing_list_column as step, doing_list_event as event,
    doing_list_item as card, staff_member,
};
use guild_core::{access::InGuild, journal, network::data_server};
use rights::{Board, Doing, ListRights};

pub use card_search::{read_for_source, search};
pub use list_changes::{change, remove};
pub use new_list::{LONGEST_BOARD_NAME, NewBoard, create, open_board};
pub use routes::routes;

/// The module, and its section.
const LISTS: &str = "doing_lists";

const LONGEST_DESCRIPTION: usize = 500;

const MOST_STEPS: usize = 20;

#[derive(Deserialize)]
pub struct ListInPath {
    list_id: String,
}

/// `GET /doing-lists`: the lists, with how many of their cards are done.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    ListRights::to(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let lists = list::Entity::find()
        .filter(list::Column::GuildId.eq(data_id))
        .order_by_asc(list::Column::CreatedAt)
        .all(db);
    let steps = step::Entity::find()
        .select_only()
        .columns([step::Column::Id, step::Column::ListId])
        .column(step::Column::IsDone)
        .filter(step::Column::GuildId.eq(data_id))
        .into_tuple::<(String, String, bool)>()
        .all(db);
    let cards = card::Entity::find()
        .select_only()
        .column(card::Column::ColumnId)
        .column_as(card::Column::Id.count(), "cards")
        .filter(card::Column::GuildId.eq(data_id))
        .group_by(card::Column::ColumnId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let (lists, steps, cards) = tokio::try_join!(lists, steps, cards)?;

    let lists: Vec<Value> = lists
        .iter()
        .map(|list| {
            let (mut total, mut done) = (0, 0);
            for (step_id, _, is_done) in steps.iter().filter(|(_, of, _)| *of == list.id) {
                let held: i64 = cards
                    .iter()
                    .filter(|(in_step, _)| in_step == step_id)
                    .map(|(_, cards)| cards)
                    .sum();
                total += held;
                if *is_done {
                    done += held;
                }
            }
            counted(list, total, done)
        })
        .collect();
    Ok(Json(json!({ "lists": lists, "modules": MODULES })).into_response())
}

fn counted(list: &list::Model, total: i64, done: i64) -> Value {
    let mut shown = shown::list(list);
    shown["counts"] = json!({ "total": total, "done": done });
    shown
}

/// `GET /doing-lists/assignees`: the staff a card can be given to.
pub async fn read_assignees(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    ListRights::to(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let members = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id))
        .order_by_asc(staff_member::Column::Username)
        .all(db)
        .await?;
    let members: Vec<Value> = members.iter().map(shown::assignee).collect();
    Ok(Json(json!({ "members": members })).into_response())
}

/// `GET /doing-lists/{list_id}`: a list with its steps, its cards and the
/// links between them.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ListInPath { list_id }): Path<ListInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Reading).await?;
    let list_id = board.list.id.as_str();
    let steps = planning_tasks::steps_of(db, list_id);
    let cards = card::Entity::find()
        .filter(card::Column::ListId.eq(list_id))
        .order_by_asc(card::Column::Position)
        .order_by_asc(card::Column::CreatedAt)
        .all(db);
    let (steps, cards) = tokio::try_join!(steps, cards)?;
    let links = card_thread::links_of(db, &board.data_id, &cards).await?;
    let steps: Vec<Value> = steps.iter().map(shown::step).collect();
    Ok(Json(json!({
        "list": shown::list(&board.list),
        "columns": steps,
        "items": shown::cards(db, &cards).await?,
        "links": links,
    }))
    .into_response())
}

/// The name the thread of a card keeps for who did something.
fn name_of(member: &InGuild) -> String {
    let session = &member.session;
    if session.username.is_empty() {
        format!("User{}", session.user_id)
    } else {
        session.username.clone()
    }
}

/// Adds a line to the thread of a card. What it tells is already done: a line
/// that can't be written doesn't make it fail.
async fn tell_thread(
    db: &ADb,
    member: &InGuild,
    board: &Board,
    card_id: &str,
    kind: &str,
    data: Option<Value>,
) {
    let line = event::ActiveModel {
        guild_id: Set(board.data_id.clone()),
        item_id: Set(card_id.to_string()),
        actor_id: Set(member.session.user_id.clone()),
        actor_name: Set(name_of(member)),
        kind: Set(kind.to_string()),
        data: Set(data),
        ..Default::default()
    };
    if let Err(error) = line.insert(db).await {
        tracing::warn!(%error, kind, "fil de la carte non mis à jour");
    }
}

fn answer_ok() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Listes de suivi",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
