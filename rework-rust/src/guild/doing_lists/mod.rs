//! `/api/dashboard/guilds/{guild_id}/doing-lists`: the boards the staff follows
//! its work on. Each list has steps, cards in them, and modules it is linked
//! to, whose elements can be pinned there as cards.
//!
//! Whoever sees the section reads them. Working on the cards and the steps is
//! moderating the section: it is the staff's tool, not a setting. Removing a
//! whole list takes the right to delete.
pub mod card_thread;
pub mod cards;
pub(in crate::guild) mod planning_tasks;
mod sent;
mod shown;
pub mod steps;

use runique::prelude::serde_json::{Value, json};
use runique::{
    db::sql_dialect::like_pattern,
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, Condition, TransactionTrait};
use unicode_normalization::UnicodeNormalization;

use self::sent::{LONGEST_NAME, MODULES, TASKS, written};
use super::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
};
use crate::{
    common::{
        db::now,
        request::{JsonBody, non_empty},
        response::Failure,
        sent_values::cut,
    },
    entities::{
        doing_list as list, doing_list_column as step, doing_list_event as event,
        doing_list_item as card, guild, staff_member,
    },
    routes::bot_rust::live_updates,
};

/// The module, and its section.
const LISTS: &str = "doing_lists";
const MOST_LISTS: u64 = 50;
const LONGEST_DESCRIPTION: usize = 500;
const LONGEST_KEY: usize = 10;
/// The steps of a list made without any.
const USUAL_STEPS: [&str; 3] = ["À faire", "En cours", "Terminé"];
const MOST_STEPS: usize = 20;
const LONGEST_SEARCH: usize = 100;
const MOST_FOUND: u64 = 10;

/// What the member is about to do.
#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Reading,
    Writing,
    /// A card, a step, a comment or a link.
    Removing,
    RemovingList,
}

/// What the member may do with the lists.
struct ListRights {
    is_admin: bool,
    lists: Rights,
}

impl ListRights {
    /// Refuses a server where the module is off, and what the member may not
    /// do there.
    async fn to(db: &ADb, member: &InGuild, doing: Doing) -> Result<Self, Failure> {
        let sections = Sections::of(db, member, LISTS).await?;
        let rights = Self {
            is_admin: member.access.can_manage_settings(),
            lists: sections.rights(LISTS),
        };
        if rights.is_admin {
            return Ok(rights);
        }
        let lists = rights.lists;
        let works = lists.can_moderate || lists.can_configure;
        let may = match doing {
            Doing::Reading => lists.can_view,
            Doing::Writing => works,
            Doing::Removing => works || lists.can_delete,
            Doing::RemovingList => lists.can_delete,
        };
        if may {
            Ok(rights)
        } else if doing == Doing::Reading {
            Err(sections::closed(LISTS))
        } else {
            Err(refused(StatusCode::FORBIDDEN, "api.list_write_closed"))
        }
    }

    /// A comment is removed by who wrote it, or by who may delete here.
    fn may_remove_any_comment(&self) -> bool {
        self.is_admin || self.lists.can_delete
    }
}

/// A list the member works on: `data_id` is the server whose data theirs uses,
/// where the lists are kept.
struct Board {
    rights: ListRights,
    data_id: String,
    list: list::Model,
}

impl Board {
    async fn open(
        db: &ADb,
        member: &InGuild,
        list_id: &str,
        doing: Doing,
    ) -> Result<Self, Failure> {
        let rights = ListRights::to(db, member, doing).await?;
        let data_id = data_server(db, &member.guild_id).await;
        let list = list::Entity::find_by_id(list_id)
            .filter(list::Column::GuildId.eq(data_id.as_str()))
            .one(db)
            .await?
            .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_not_found"))?;
        Ok(Self {
            rights,
            data_id,
            list,
        })
    }

    /// The card `id` of the list.
    async fn card(&self, db: &ADb, id: &str) -> Result<card::Model, Failure> {
        card::Entity::find_by_id(id)
            .filter(card::Column::ListId.eq(self.list.id.as_str()))
            .filter(card::Column::GuildId.eq(self.data_id.as_str()))
            .one(db)
            .await?
            .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_card_not_found"))
    }
}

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

/// `POST /doing-lists`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let list = add(&engine.db, &member, &body).await?;
    let details = format!("« {} ».", list.name);
    note(&engine.db, &member, "Création liste de suivi", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let answer = json!({ "list": counted(&list, 0, 0) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn add(db: &ADb, member: &InGuild, body: &Value) -> Result<list::Model, Failure> {
    ListRights::to(db, member, Doing::Writing).await?;
    let name = name_in(body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let mut steps: Vec<String> = body
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|name| written(Some(name), LONGEST_NAME))
        .take(MOST_STEPS)
        .collect();
    if steps.is_empty() {
        steps = USUAL_STEPS.map(String::from).to_vec();
    }

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit,
    // or take the same key.
    guild::Entity::find_by_id(data_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let lists = list::Entity::find()
        .filter(list::Column::GuildId.eq(data_id))
        .count(&transaction)
        .await?;
    if lists >= MOST_LISTS {
        let why = tf("api.list_limit", &[MOST_LISTS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    // A key asked for and already taken gets a number, instead of a refusal.
    let wanted = written(body.get("key"), LONGEST_KEY).unwrap_or_else(|| key_from(&name));
    let key = free_key(&transaction, data_id, &wanted, None)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_key_invalid"))?;
    let list = list::ActiveModel {
        guild_id: Set(data_id.to_string()),
        name: Set(name),
        key: Set(key),
        description: Set(written(body.get("description"), LONGEST_DESCRIPTION)),
        modules: Set(Some(sent::modules(body.get("modules")))),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    // The last of the steps a list starts with holds the finished cards.
    let last = steps.len() - 1;
    for (position, name) in steps.into_iter().enumerate() {
        step::ActiveModel {
            list_id: Set(list.id.clone()),
            guild_id: Set(data_id.to_string()),
            name: Set(name),
            position: Set(position as i32),
            is_done: Set(last > 0 && position == last),
            ..Default::default()
        }
        .insert(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(list)
}

/// A list another module opens for its own follow-up.
pub(in crate::guild) struct NewBoard<'a> {
    pub name: String,
    pub description: &'a str,
    /// The names to draw the key from, the first that gives a free one wins.
    pub wanted_keys: [String; 2],
    pub created_by_id: &'a str,
}

/// The longest name of a list.
pub(in crate::guild) const LONGEST_BOARD_NAME: usize = LONGEST_NAME;

/// Writes `board` with the usual steps, linked to no module. To call inside
/// the transaction that ties the list to what it follows.
pub(in crate::guild) async fn open_board<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    board: NewBoard<'_>,
) -> Result<list::Model, DbErr> {
    let [first, second] = &board.wanted_keys;
    let key = match free_key(db, data_id, &key_from(first), None).await? {
        Some(key) => Some(key),
        None => free_key(db, data_id, second, None).await?,
    };
    let key = key.ok_or_else(|| DbErr::Custom("aucune clé de liste libre".to_string()))?;
    let list = list::ActiveModel {
        guild_id: Set(data_id.to_string()),
        name: Set(board.name),
        key: Set(key),
        description: Set(Some(board.description.to_string())),
        modules: Set(Some(Vec::new())),
        created_by_id: Set(board.created_by_id.to_string()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let last = USUAL_STEPS.len() - 1;
    for (position, name) in USUAL_STEPS.into_iter().enumerate() {
        step::ActiveModel {
            list_id: Set(list.id.clone()),
            guild_id: Set(data_id.to_string()),
            name: Set(name.to_string()),
            position: Set(position as i32),
            is_done: Set(position == last),
            ..Default::default()
        }
        .insert(db)
        .await?;
    }
    Ok(list)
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

#[derive(Deserialize)]
pub struct Searched {
    #[serde(default, deserialize_with = "non_empty")]
    q: Option<String>,
}

/// `GET /doing-lists/search?q=`: the cards of the server by their title or
/// their reference (`BOUT-12`), to link one to another.
pub async fn search(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(searched): Query<Searched>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    ListRights::to(db, &member, Doing::Reading).await?;
    let searched = searched.q.unwrap_or_default();
    let searched = cut(searched.trim(), LONGEST_SEARCH);
    if searched.is_empty() {
        return Ok(Json(json!({ "items": [] })).into_response());
    }
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();

    let mut wanted =
        Condition::any().add(card::Column::Title.ilike(like_pattern("%", searched, "%")));
    if let Some((key, number)) = reference_in(searched) {
        let list_id = list::Entity::find()
            .select_only()
            .column(list::Column::Id)
            .filter(list::Column::GuildId.eq(data_id))
            .filter(list::Column::Key.eq(key))
            .into_tuple::<String>()
            .one(db)
            .await?;
        if let Some(list_id) = list_id {
            wanted = wanted.add(
                Condition::all()
                    .add(card::Column::ListId.eq(list_id))
                    .add(card::Column::Number.eq(number)),
            );
        }
    }
    let found = card::Entity::find()
        .filter(card::Column::GuildId.eq(data_id))
        .filter(wanted)
        .order_by_desc(card::Column::UpdatedAt)
        .limit(MOST_FOUND)
        .all(db)
        .await?;
    let found = shown::references(db, found).await?;
    let found: Vec<Value> = found.iter().map(shown::Reference::shown).collect();
    Ok(Json(json!({ "items": found })).into_response())
}

/// `bout-12` gives `BOUT` and 12; `None` for what isn't a reference.
fn reference_in(text: &str) -> Option<(String, i32)> {
    let (key, number) = text.rsplit_once('-')?;
    let is_number = (1..=6).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    let key = key.to_ascii_uppercase();
    if !is_number || !is_key(&key) {
        return None;
    }
    Some((key, number.parse().ok()?))
}

/// A letter, then letters or digits: 2 to 10 in all (`BOUT`, `S3`, `KOTBO`).
fn is_key(key: &str) -> bool {
    let mut characters = key.bytes();
    (2..=LONGEST_KEY).contains(&key.len())
        && characters
            .next()
            .is_some_and(|first| first.is_ascii_uppercase())
        && characters.all(|next| next.is_ascii_uppercase() || next.is_ascii_digit())
}

/// The key offered for the name of a list: its first 4 letters or digits,
/// without their accents.
fn key_from(name: &str) -> String {
    let letters: String = name
        .nfd()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_uppercase())
        .collect();
    let starts_with_letter = letters.starts_with(|first: char| first.is_ascii_alphabetic());
    let key: String = if starts_with_letter {
        letters.chars().take(4).collect()
    } else {
        format!("L{}", letters.chars().take(3).collect::<String>())
    };
    if key.len() >= 2 {
        key
    } else {
        "LS".to_string()
    }
}

/// A key nobody has on the server: the one wanted when it is free, else the
/// same with a number (`BOUT`, `BOUT2`…). `None` for a key of the wrong form.
async fn free_key<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    wanted: &str,
    but_of: Option<&str>,
) -> Result<Option<String>, DbErr> {
    let wanted = wanted.trim().to_uppercase();
    if !is_key(&wanted) {
        return Ok(None);
    }
    let mut taken = list::Entity::find()
        .select_only()
        .column(list::Column::Key)
        .filter(list::Column::GuildId.eq(data_id))
        .filter(list::Column::Key.starts_with(wanted.as_str()));
    if let Some(list_id) = but_of {
        taken = taken.filter(list::Column::Id.ne(list_id));
    }
    let taken: HashSet<String> = taken
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    if !taken.contains(&wanted) {
        return Ok(Some(wanted));
    }
    Ok((2..1000).find_map(|number| {
        let number = number.to_string();
        let kept = LONGEST_KEY - number.len();
        let numbered = format!("{}{number}", &wanted[..wanted.len().min(kept)]);
        (!taken.contains(&numbered)).then_some(numbered)
    }))
}

#[derive(Deserialize)]
pub struct SourceInPath {
    source: String,
}

/// `GET /doing-lists/for/{source}`: the lists that take the elements of a
/// module, and the elements already pinned there, for the button on the pages
/// of the module.
pub async fn read_for_source(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SourceInPath { source }): Path<SourceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    ListRights::to(db, &member, Doing::Reading).await?;
    let source = source.as_str();
    let from_planning = source == TASKS;
    if !from_planning && !MODULES.contains(&source) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.list_source_unknown"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let lists = list::Entity::find()
        .filter(list::Column::GuildId.eq(data_id))
        .order_by_asc(list::Column::CreatedAt)
        .all(db)
        .await?;
    // A task of the planning goes in any list.
    let lists: Vec<&list::Model> = lists
        .iter()
        .filter(|list| {
            from_planning || list.modules.iter().flatten().any(|module| module == source)
        })
        .collect();

    let mut pinned = Vec::new();
    if !lists.is_empty() {
        let cards = card::Entity::find()
            .select_only()
            .columns([card::Column::Id, card::Column::ListId])
            .column(if from_planning {
                card::Column::StaffTaskId
            } else {
                card::Column::SourceId
            })
            .filter(card::Column::GuildId.eq(data_id))
            .filter(card::Column::ListId.is_in(lists.iter().map(|list| list.id.as_str())));
        let cards = if from_planning {
            cards.filter(card::Column::StaffTaskId.is_not_null())
        } else {
            cards.filter(card::Column::SourceModule.eq(source))
        };
        pinned = cards
            .into_tuple::<(String, String, Option<String>)>()
            .all(db)
            .await?;
    }
    let lists: Vec<Value> = lists
        .iter()
        .map(|list| json!({ "id": list.id, "name": list.name }))
        .collect();
    let pinned: Vec<Value> = pinned
        .iter()
        .map(|(id, list_id, source_id)| json!({ "id": id, "listId": list_id, "sourceId": source_id }))
        .collect();
    Ok(Json(json!({ "lists": lists, "items": pinned })).into_response())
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

/// `PATCH /doing-lists/{list_id}`: changes the fields sent.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Writing).await?;
    let mut changes = list::ActiveModel {
        id: Unchanged(board.list.id.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    // A new key renames every reference (BOUT-12 becomes SHOP-12): the links
    // hold by identifier, none breaks.
    if body.get("key").is_some() {
        let wanted = written(body.get("key"), LONGEST_KEY).unwrap_or_default();
        let wanted = wanted.to_uppercase();
        let key = free_key(db, &board.data_id, &wanted, Some(&board.list.id))
            .await?
            .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_key_invalid"))?;
        if key != wanted {
            let why = tf("api.list_key_taken", &[wanted]);
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        }
        changes.key = Set(key);
        fields.push("key");
    }
    if body.get("name").is_some() {
        changes.name = Set(name_in(&body)?);
        fields.push("name");
    }
    if body.get("description").is_some() {
        changes.description = Set(written(body.get("description"), LONGEST_DESCRIPTION));
        fields.push("description");
    }
    // A module unlinked keeps its elements already pinned: what is followed
    // isn't lost, no more is added.
    if body.get("modules").is_some() {
        changes.modules = Set(Some(sent::modules(body.get("modules"))));
        fields.push("modules");
    }
    let list = changes.update(db).await?;
    let fields = if fields.is_empty() {
        "aucun changement".to_string()
    } else {
        fields.join(", ")
    };
    let details = format!("« {} » : {fields}.", list.name);
    note(db, &member, "Modification liste de suivi", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "list": shown::list(&list) })).into_response())
}

/// `DELETE /doing-lists/{list_id}`, with its steps and its cards.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::RemovingList).await?;
    list::Entity::delete_by_id(board.list.id.as_str())
        .exec(db)
        .await?;
    let details = format!("« {} ».", board.list.name);
    note(db, &member, "Suppression liste de suivi", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(ok())
}

fn name_in(body: &Value) -> Result<String, Failure> {
    written(body.get("name"), LONGEST_NAME)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_name_missing"))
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

fn ok() -> Response {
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
