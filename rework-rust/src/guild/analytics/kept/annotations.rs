//! `/analytics/annotations`: dated notes put on the curves ("tournament",
//! "ad on X"). Whoever reads the statistics writes them.
use chrono::NaiveDate;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use crate::{
    Asked, enter_to_read, enter_to_write,
    reading::periods::{self, Range},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord_people::identities;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::iso_date, sent_values::length};
use entities_measures::analytics_annotation::{ActiveModel, Column, Entity};
use entities_servers::member_profile as profile;
use guild_core::{
    access::{InGuild, Own},
    hold_server,
    network::data_server,
};

const LONGEST_LABEL: usize = 80;
const MOST_PER_SERVER: u64 = 1000;
const MOST_LISTED: u64 = 300;
const AVATAR_SIZE: u16 = 64;

#[derive(Deserialize)]
pub struct NoteInPath {
    id: String,
}

/// A day written `YYYY-MM-DD`, `None` for anything else.
fn day_in(sent: Option<&Value>) -> Option<&str> {
    let day = sent?.as_str()?;
    let has_the_form = day.len() == 10
        && day.bytes().enumerate().all(|(place, byte)| match place {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    (has_the_form && NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok()).then_some(day)
}

/// `POST /analytics/annotations`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let Some(day) = day_in(body.get("dateKey")) else {
        let why = t("api.annotation_date_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    // Runs of spaces and line breaks count for one space.
    let label = body
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    if label.is_empty() || length(&label) > LONGEST_LABEL {
        let why = tf("api.annotation_label_invalid", &[LONGEST_LABEL]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let guild_id = member.guild_id.as_str();
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let kept = search!(Entity => GuildId eq guild_id)
        .into_select()
        .count(&transaction)
        .await?;
    if kept >= MOST_PER_SERVER {
        let why = t("api.annotation_limit");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let note = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        author_id: Set(member.session.user_id.clone()),
        date_key: Set(day.to_string()),
        label: Set(label),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": note.id }))).into_response())
}

/// `DELETE /analytics/annotations/{id}`: the author removes their note, an
/// administrator any of them.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(NoteInPath { id }): Path<NoteInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let author: Option<String> = Entity::find_by_id(id.as_str())
        .select_only()
        .column(Column::AuthorId)
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .into_tuple()
        .one(db)
        .await?;
    let Some(author_id) = author else {
        let why = t("api.annotation_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if author_id != member.session.user_id && !member.access.can_manage_settings() {
        let why = t("api.annotation_author_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Entity::delete_by_id(id).exec(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedNote<'a> {
    pub id: &'a str,
    pub date_key: &'a str,
    pub label: &'a str,
    pub author_id: &'a str,
    pub author_name: Option<&'a str>,
    pub created_at: String,
}

/// `GET /analytics/annotations`: the notes of the period asked, the oldest
/// day first, each with the name of its author.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let range = Range::asked(&asked);
    let guild_id = member.guild_id.as_str();

    // The notes stay with their own server, even inside a network.
    let notes = search!(
        Entity =>
        GuildId eq guild_id,
        DateKey range (periods::key(range.start), periods::key(range.end)),
        asc DateKey,
        asc CreatedAt
    )
    .limit(MOST_LISTED)
    .all(db)
    .await?;

    let mut met = HashSet::new();
    let author_ids: Vec<&str> = notes
        .iter()
        .map(|note| note.author_id.as_str())
        .filter(|author_id| met.insert(*author_id))
        .collect();
    type Names = (String, Option<String>, Option<String>, Option<String>);
    let profiles = async {
        if author_ids.is_empty() {
            return Ok(Vec::new());
        }
        let data_id = data_server(db, guild_id).await;
        profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::GlobalName,
                profile::Column::Username,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::UserId.is_in(author_ids.iter().copied()))
            .into_tuple::<Names>()
            .all(db)
            .await
    };
    // Those the server shows under a name of their own, then what their
    // profile says.
    let (profiles, shown) = tokio::join!(
        profiles,
        identities::of_members(db, guild_id, &author_ids, AVATAR_SIZE),
    );
    let (profiles, shown) = (profiles?, shown.unwrap_or_default());
    let mut names: HashMap<&str, &str> = profiles
        .iter()
        .filter_map(|(user_id, shown_name, account_name, username)| {
            let name = shown_name.as_ref().or(account_name.as_ref());
            Some((user_id.as_str(), name.or(username.as_ref())?.as_str()))
        })
        .collect();
    names.extend(
        shown
            .iter()
            .map(|(id, identity)| (id.as_str(), identity.name.as_str())),
    );

    let notes: Vec<_> = notes
        .iter()
        .map(|note| ListedNote {
            id: &note.id,
            date_key: &note.date_key,
            label: &note.label,
            author_id: &note.author_id,
            author_name: names.get(note.author_id.as_str()).copied(),
            created_at: iso_date(&note.created_at),
        })
        .collect();
    Ok(Json(notes).into_response())
}
