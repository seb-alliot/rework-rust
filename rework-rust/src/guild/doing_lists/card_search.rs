//! Finding a card, and the cards of an element.
use runique::prelude::Serialize;
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use sea_orm::Condition;

use super::{
    new_list::is_key,
    refused,
    rights::{Doing, ListRights},
    shown,
};
use crate::sent::{MODULES, TASKS};
use base_web::{request::non_empty, response::Failure};
use base_writing::sent_values::cut_text;
use entities_team::{doing_list as list, doing_list_item as card};
use guild_core::{access::InGuild, network::data_server};

const LONGEST_SEARCH: usize = 100;

const MOST_FOUND: u64 = 10;

#[derive(Deserialize)]
pub struct Searched {
    #[serde(default, deserialize_with = "non_empty")]
    q: Option<String>,
}

#[derive(Serialize)]
pub struct ItemsAnswer {
    pub items: Vec<Value>,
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
    let searched = cut_text(searched.trim(), LONGEST_SEARCH);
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
    Ok(Json(ItemsAnswer { items: found }).into_response())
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

#[derive(Deserialize)]
pub struct SourceInPath {
    source: String,
}

#[derive(Serialize)]
pub struct ListsAnswer<'a> {
    pub lists: Vec<ListedList<'a>>,
    pub items: Vec<ListedPinned<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPinned<'a> {
    pub id: &'a str,
    pub list_id: &'a str,
    pub source_id: Option<&'a str>,
}

#[derive(Serialize)]
pub struct ListedList<'a> {
    pub id: &'a str,
    pub name: &'a str,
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
    let lists: Vec<_> = lists
        .iter()
        .map(|list| ListedList {
            id: &list.id,
            name: &list.name,
        })
        .collect();
    let pinned: Vec<_> = pinned
        .iter()
        .map(|(id, list_id, source_id)| ListedPinned {
            id,
            list_id,
            source_id: source_id.as_deref(),
        })
        .collect();
    Ok(Json(ListsAnswer {
        lists,
        items: pinned,
    })
    .into_response())
}
