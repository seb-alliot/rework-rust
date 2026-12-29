//! The cards named elsewhere, by their key: in a link, or among what a search
//! found.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use entities_team::{doing_list as list, doing_list_column as step, doing_list_item as card};

/// What a card named elsewhere is read for.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "card::Entity")]
pub struct NamedCard {
    id: String,
    list_id: String,
    column_id: String,
    number: i32,
    title: String,
    kind: String,
}

/// A card named elsewhere, in a link or among what a search found.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub id: String,
    list_id: String,
    /// `BOUT-12`: the key of its list and its number there.
    pub key: String,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "done")]
    is_done: bool,
}

/// The references of `cards`, in their order.
pub async fn references(db: &ADb, cards: Vec<NamedCard>) -> Result<Vec<Reference>, DbErr> {
    if cards.is_empty() {
        return Ok(Vec::new());
    }
    let keys = list::Entity::find()
        .select_only()
        .columns([list::Column::Id, list::Column::Key])
        .filter(list::Column::Id.is_in(cards.iter().map(|card| card.list_id.as_str())))
        .into_tuple::<(String, String)>()
        .all(db);
    let done_steps = step::Entity::find()
        .select_only()
        .column(step::Column::Id)
        .filter(step::Column::Id.is_in(cards.iter().map(|card| card.column_id.as_str())))
        .filter(step::Column::IsDone.eq(true))
        .into_tuple::<String>()
        .all(db);
    let (keys, done_steps) = tokio::try_join!(keys, done_steps)?;
    let keys: HashMap<String, String> = keys.into_iter().collect();
    let done_steps: HashSet<String> = done_steps.into_iter().collect();
    Ok(cards
        .into_iter()
        .map(|card| Reference {
            key: format!(
                "{}-{}",
                keys.get(&card.list_id).map_or("?", String::as_str),
                card.number
            ),
            is_done: done_steps.contains(&card.column_id),
            id: card.id,
            list_id: card.list_id,
            title: card.title,
            kind: card.kind,
        })
        .collect())
}
