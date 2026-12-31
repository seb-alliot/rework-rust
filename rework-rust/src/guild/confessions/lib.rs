//! `/api/dashboard/guilds/{guild_id}/confessions`: what the members confide without
//! their name, who read the name of an author, and how the staff watches over it.
//! The bot posts the confessions and their replies.
mod answers;
pub mod formulaires;
pub mod panel;
pub mod posts;
mod routes;
pub mod settings;
pub mod settings_changes;

pub use answers::{ConfessionsAnswer, ListedConfession, ListedReveal, SavedSettings};
pub use routes::routes;
use runique::{prelude::*, translation::t};

use base_database::{data_server::data_server, server_part::ServerPart};
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_community_life::{
    confession::{self, ConfessionStatus},
    confession_reply as reply, confession_reveal as reveal,
};
use guild_core::{access::InGuild, features::sections::Sections};
use settings::Settings;

/// The module, and its section.
const CONFESSIONS: &str = "confessions";
/// The last ones the page shows, of the confessions and of the reveals.
const MOST_LISTED: u64 = 50;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 64;

/// A confession without who wrote it: its key, its number, its text, when it was
/// written and removed, and where it stands.
type Told = (
    Pk,
    i32,
    String,
    NaiveDateTime,
    Option<NaiveDateTime>,
    ConfessionStatus,
);

/// An author read: the key, by whom, why, the reply it was of, when, and the number of
/// the confession.
type Revealed = (Pk, String, Option<String>, Option<Pk>, NaiveDateTime, i32);

/// A refusal with the text `api.{code}`, and the code for the page to say it its own way.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::refused_with(status, &t(&format!("api.{code}")), Some(code))
}

fn unknown_server() -> Failure {
    refused(StatusCode::NOT_FOUND, "conf_guild_not_found")
}

async fn last_confessions(db: &ADb, data_id: &str) -> Result<Vec<Told>, DbErr> {
    use confession::Column;
    search!(confession::Entity => GuildId eq data_id, desc Number)
        .into_select()
        .select_only()
        .columns([
            Column::Id,
            Column::Number,
            Column::Content,
            Column::CreatedAt,
            Column::DeletedAt,
            Column::Status,
        ])
        .limit(MOST_LISTED)
        .into_tuple()
        .all(db)
        .await
}

/// How many replies each of these confessions still has; none for one without.
async fn replies_of(db: &ADb, told: &[Told]) -> Result<HashMap<Pk, i64>, DbErr> {
    let ids: Vec<Pk> = told.iter().map(|(id, ..)| id.clone()).collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let counted: Vec<(Pk, i64)> = search!(reply::Entity => ConfessionId in (ids), DeletedAt isnull)
        .into_select()
        .select_only()
        .column(reply::Column::ConfessionId)
        .column_as(reply::Column::Id.count(), "replies")
        .group_by(reply::Column::ConfessionId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counted.into_iter().collect())
}

async fn last_reveals(db: &ADb, data_id: &str) -> Result<Vec<Revealed>, DbErr> {
    use reveal::Column;
    search!(reveal::Entity => join ConfessionId, GuildId eq data_id, desc CreatedAt)
        .into_select()
        .select_only()
        .columns([
            Column::Id,
            Column::RevealedBy,
            Column::Reason,
            Column::ReplyId,
            Column::CreatedAt,
        ])
        .column(confession::Column::Number)
        .limit(MOST_LISTED)
        .into_tuple()
        .all(db)
        .await
}

/// `GET /confessions`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, CONFESSIONS).await?;
    let guild_id = member.guild_id.as_str();
    // The settings are the server's own, the confessions those of its network.
    let data_id = data_server(db, guild_id).await;

    let (config, (told, replies), reveals) = tokio::try_join!(
        Settings::of_server(db, guild_id),
        async {
            let told = last_confessions(db, &data_id).await?;
            let replies = replies_of(db, &told).await?;
            Ok((told, replies))
        },
        last_reveals(db, &data_id),
    )?;
    let readers = identities::once_each(reveals.iter().map(|(_, by, ..)| by.as_str()));
    let known = identities::of_members(db, guild_id, &readers, PICTURE).await?;

    let confessions = told
        .iter()
        .map(
            |(id, number, content, created_at, deleted_at, status)| ListedConfession {
                number: *number,
                content,
                created_at: iso_date(created_at),
                deleted_at: deleted_at.as_ref().map(iso_date),
                status,
                replies: replies.get(id).copied().unwrap_or_default(),
            },
        )
        .collect();
    let reveals = reveals
        .iter()
        .map(|(id, by, reason, reply_id, created_at, number)| {
            let (name, _) = identities::name_and_picture(&known, by);
            ListedReveal {
                id: id.to_string(),
                revealed_by: by,
                reason: reason.as_deref(),
                created_at: iso_date(created_at),
                number: *number,
                is_reply: reply_id.is_some(),
                revealed_by_name: name.unwrap_or(by),
            }
        })
        .collect();
    Ok(Json(ConfessionsAnswer {
        config: config.ok_or_else(unknown_server)?,
        confessions,
        reveals,
    })
    .into_response())
}
