//! `/api/dashboard/guilds/{guild_id}/language`: a server changes the language the bot
//! speaks. The panels already on Discord stay in the former one until they are written
//! again (`panels`).
pub mod panels;

use runique::prelude::{serde_json::Value, *};

use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::languages::AVAILABLE;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    language::{self, Spoken},
};
use panels::Report;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/language" => get(read).patch(change), name = "language",
    }
}

#[derive(Serialize)]
pub struct Answer {
    mode: &'static str,
    locale: &'static str,
    detected: Option<&'static str>,
    available: &'static [&'static str],
    /// Only when the language is another one.
    pub rerender: Option<Report>,
}

impl Answer {
    fn of(spoken: &Spoken, rerender: Option<Report>) -> Self {
        Self {
            mode: spoken.mode(),
            locale: spoken.locale(),
            detected: spoken.detected,
            available: &AVAILABLE,
            rerender,
        }
    }
}

async fn read(Extension(engine): Extension<AEngine>, member: InGuild) -> Result<Response, Failure> {
    let spoken = Spoken::on(&engine.db, &member.guild_id).await?;
    Ok(Json(Answer::of(&spoken, None)).into_response())
}

/// `{ language }`, `null` for that of the Discord server, which `{ mode: "auto" }` asks
/// for too.
async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_auto = sent["mode"] == "auto" || sent.get("language").is_some_and(Value::is_null);
    let chosen = if is_auto {
        None
    } else {
        let asked = sent["language"].as_str().filter(|asked| !asked.is_empty());
        let asked = asked.ok_or_else(|| Failure::wrong("api.bot_language_invalid"))?;
        Some(language::closest(asked))
    };
    let answer = save(&engine, &member.guild_id, chosen).await?;
    Ok(Json(answer).into_response())
}

/// Makes the bot speak `language` on the server, that of the Discord server without one,
/// and writes the published panels again.
pub async fn save(
    engine: &AEngine,
    guild_id: &str,
    language: Option<&str>,
) -> Result<Answer, Failure> {
    let Changed { before, after } = choose(engine, guild_id, language).await?;
    let rerender = if before.locale() == after.locale() {
        None
    } else {
        Some(panels::write_again(engine, guild_id).await?)
    };
    Ok(Answer::of(&after, rerender))
}

pub struct Changed {
    pub before: Spoken,
    pub after: Spoken,
}

/// Only the choice, without its panels.
pub async fn choose(
    engine: &AEngine,
    guild_id: &str,
    language: Option<&str>,
) -> Result<Changed, DbErr> {
    let before = Spoken::on(&engine.db, guild_id).await?;
    let changes = guild::ActiveModel {
        id: Set(guild_id.to_string()),
        language: Set(language.map(str::to_string)),
        ..Default::default()
    };
    create_or_change(&engine.db, changes, &[guild::Column::Id]).await?;
    forget_server_at_once(engine, guild_id).await;
    let after = Spoken {
        chosen: language.and_then(language::known),
        ..before
    };
    Ok(Changed { before, after })
}
