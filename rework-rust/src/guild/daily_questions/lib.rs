//! `/api/dashboard/guilds/{guild_id}/daily-questions`: the questions the bot posts at a
//! fixed interval, by series, and those the members suggest. The bot posts them, takes
//! the answers and reveals them. They belong to the module of the events.
mod answers;
pub mod formulaires;
pub mod questions;
mod routes;
pub mod series_changes;
pub mod written_question;

pub use answers::{ListedQuestion, ListedSeries, SavedRow, SeriesAnswer};
pub use routes::routes;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_discord_people::identities;
use base_web::response::Failure;
use entities_community_life::{
    daily_question::{self as question, DailyQuestionStatus},
    daily_question_response as response, daily_question_series as series,
};
use guild_core::{access::InGuild, features::sections::Sections, journal};

/// The module, and its section.
const EVENTS: &str = "events";
/// Of those revealed, for each series.
const MOST_REVEALED: u64 = 10;
/// The size of the pictures, in pixels: the page only shows the names.
const PICTURE: u16 = 64;

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

fn unknown_series() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.qotd_series_not_found")
}

/// Says in the journal what the member did.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    journal::note_by_hand(db, member, "Questions du jour", action, details).await;
}

/// The series `id`, when it is one of this server.
async fn series_of(db: &ADb, guild_id: &str, id: &str) -> Result<series::Model, Failure> {
    search!(series::Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(unknown_series)
}

/// The questions of the series `ids`: those to come and the open ones, the oldest first,
/// then the last ones revealed.
async fn questions_of(db: &ADb, ids: &[Pk]) -> Result<Vec<question::Model>, DbErr> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let revealed = DailyQuestionStatus::Revealed;
    let mut questions =
        search!(question::Entity => SeriesId in (ids), Status ne revealed, asc CreatedAt)
            .all(db)
            .await?;
    for id in ids {
        let revealed = DailyQuestionStatus::Revealed;
        let last = search!(question::Entity =>
            SeriesId eq id.clone(), Status eq revealed, desc PublishedAt)
        .limit(MOST_REVEALED)
        .all(db)
        .await?;
        questions.extend(last);
    }
    Ok(questions)
}

/// How many answered each of these questions; none for one without an answer.
async fn responses_of(db: &ADb, questions: &[question::Model]) -> Result<HashMap<Pk, i64>, DbErr> {
    let ids: Vec<Pk> = questions.iter().map(|asked| asked.id.clone()).collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let counted: Vec<(Pk, i64)> = search!(response::Entity => QuestionId in (ids))
        .into_select()
        .select_only()
        .column(response::Column::QuestionId)
        .column_as(response::Column::Id.count(), "responses")
        .group_by(response::Column::QuestionId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counted.into_iter().collect())
}

/// `GET /daily-questions`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, EVENTS).await?;
    let guild_id = member.guild_id.as_str();

    let all = search!(series::Entity => GuildId eq guild_id, asc CreatedAt)
        .all(db)
        .await?;
    let ids: Vec<Pk> = all.iter().map(|series| series.id.clone()).collect();
    let questions = questions_of(db, &ids).await?;
    let authors = identities::once_each(questions.iter().map(|asked| asked.author_id.as_str()));
    let (responses, known) = tokio::try_join!(
        responses_of(db, &questions),
        identities::of_members(db, guild_id, &authors, PICTURE),
    )?;

    let series = all
        .iter()
        .map(|series| {
            let its_own = questions
                .iter()
                .filter(|asked| asked.series_id == series.id);
            let its_own = its_own.map(|asked| {
                let (author, _) = identities::name_and_picture(&known, &asked.author_id);
                let count = responses.get(&asked.id).copied().unwrap_or_default();
                ListedQuestion::of(asked, author, count)
            });
            ListedSeries::of(series, its_own.collect())
        })
        .collect();
    Ok(Json(SeriesAnswer { series }).into_response())
}
