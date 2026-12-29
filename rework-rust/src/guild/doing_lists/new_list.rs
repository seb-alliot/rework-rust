//! Creating a list.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, tf},
    utils::aliases::ADb,
};

use super::{
    CountedList, Counts, LONGEST_DESCRIPTION, MOST_STEPS, answer_of,
    list_changes::name_in,
    note, refused,
    rights::{Doing, ListRights},
    sent, shown,
};
use crate::sent::{LONGEST_NAME, non_empty_text};
use base_bot::told::live_updates;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{doing_list as list, doing_list_column as step};
use guild_core::{
    access::{InGuild, Own},
    hold_server, language,
    network::data_server,
};
use unicode_normalization::UnicodeNormalization;

const MOST_LISTS: u64 = 50;

pub(super) const LONGEST_KEY: usize = 10;

/// The steps of a list made without any, in the language of its server.
fn usual_steps(lang: Lang) -> Vec<String> {
    let keys = ["to_do", "doing", "done"];
    keys.map(|key| lang.get(&format!("defaults.list_step_{key}")).into_owned())
        .to_vec()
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
    let list = CountedList {
        list: shown::list(&list),
        counts: Counts::default(),
    };
    Ok((StatusCode::CREATED, answer_of("list", list)).into_response())
}

pub(super) async fn add(db: &ADb, member: &InGuild, body: &Value) -> Result<list::Model, Failure> {
    ListRights::to(db, member, Doing::Writing).await?;
    let name = name_in(body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();
    let mut steps: Vec<String> = body
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|name| non_empty_text(Some(name), LONGEST_NAME))
        .take(MOST_STEPS)
        .collect();
    if steps.is_empty() {
        steps = usual_steps(language::spoken_on(db, &member.guild_id).await);
    }

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit,
    // or take the same key.
    hold_server(&transaction, data_id).await?;
    let lists = search!(list::Entity => GuildId eq data_id)
        .into_select()
        .count(&transaction)
        .await?;
    if lists >= MOST_LISTS {
        let why = tf("api.list_limit", &[MOST_LISTS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    // A key asked for and already taken gets a number, instead of a refusal.
    let wanted = non_empty_text(body.get("key"), LONGEST_KEY).unwrap_or_else(|| key_from(&name));
    let key = free_key(&transaction, data_id, &wanted, None)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_key_invalid"))?;
    let list = list::ActiveModel {
        guild_id: Set(data_id.to_string()),
        name: Set(name),
        key: Set(key),
        description: Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION)),
        modules: Set(Some(sent::modules(body.get("modules")))),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    add_steps(&transaction, &list, steps).await?;
    transaction.commit().await?;
    Ok(list)
}

/// A list another module opens for its own follow-up.
pub struct NewBoard<'a> {
    pub name: String,
    pub description: &'a str,
    /// The names to draw the key from, the first that gives a free one wins.
    pub wanted_keys: [String; 2],
    pub created_by_id: &'a str,
    /// The language of its steps.
    pub lang: Lang,
}

/// The longest name of a list.
pub const LONGEST_BOARD_NAME: usize = LONGEST_NAME;

/// Writes `board` with the usual steps, linked to no module. To call inside
/// the transaction that ties the list to what it follows.
pub async fn open_board<C: ConnectionTrait>(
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
    add_steps(db, &list, usual_steps(board.lang)).await?;
    Ok(list)
}

/// Writes the steps `list` starts with, one at least. The last of several holds
/// the finished cards.
async fn add_steps<C: ConnectionTrait>(
    db: &C,
    list: &list::Model,
    names: Vec<String>,
) -> Result<(), DbErr> {
    let count = names.len();
    let steps = (1..).zip(names).map(|(place, name)| step::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        list_id: Set(list.id.clone()),
        guild_id: Set(list.guild_id.clone()),
        name: Set(name),
        position: Set(place as i32 - 1),
        is_done: Set(count > 1 && place == count),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    });
    step::Entity::insert_many(steps)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// A letter, then letters or digits: 2 to 10 in all (`BOUT`, `S3`, `KOTBO`).
pub(super) fn is_key(key: &str) -> bool {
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
pub(super) async fn free_key<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    wanted: &str,
    but_of: Option<&str>,
) -> Result<Option<String>, DbErr> {
    let wanted = wanted.trim().to_uppercase();
    if !is_key(&wanted) {
        return Ok(None);
    }
    let mut taken = search!(list::Entity => GuildId eq data_id, Key startswith wanted.as_str())
        .into_select()
        .select_only()
        .column(list::Column::Key);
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
