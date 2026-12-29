//! `/api/dashboard/guilds/{guild_id}/quests`: what members do to earn rewards.
mod definition;
pub mod formulaires;
mod routes;
pub mod rules;
pub mod storage;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use self::{
    definition::Definition,
    storage::{ShownQuest, quest_as_json},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use guild_core::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
};

/// The module, and its section.
const QUESTS: &str = "quests";
/// The quests are shown with the economy: its rules apply to them too.
const ECONOMY: &str = "economy";

/// What the member may do with the quests.
pub struct QuestRights {
    quests: Rights,
    economy: Rights,
}

impl QuestRights {
    async fn of(db: &ADb, member: &InGuild) -> Result<Self, Failure> {
        let sections = Sections::of(db, member, QUESTS).await?;
        Ok(Self {
            quests: sections.rights(QUESTS),
            economy: sections.rights(ECONOMY),
        })
    }

    pub fn may_write(&self) -> bool {
        self.check_write().is_ok()
    }

    pub fn may_delete(&self) -> bool {
        self.check_delete().is_ok()
    }

    fn check_read(&self) -> Result<(), Failure> {
        if !self.quests.can_view {
            return Err(sections::closed(QUESTS));
        }
        self.check_economy_shown()
    }

    fn check_write(&self) -> Result<(), Failure> {
        if !self.quests.can_configure {
            return Err(sections::admins_only());
        }
        self.check_economy_shown()?;
        if !self.economy.can_configure {
            return Err(refused(StatusCode::FORBIDDEN, "api.quests_write_closed"));
        }
        Ok(())
    }

    fn check_delete(&self) -> Result<(), Failure> {
        if !self.quests.can_delete {
            return Err(sections::admins_only());
        }
        self.check_economy_shown()?;
        if !self.economy.can_delete {
            return Err(refused(StatusCode::FORBIDDEN, "api.quests_delete_closed"));
        }
        Ok(())
    }

    fn check_economy_shown(&self) -> Result<(), Failure> {
        if !self.economy.can_view {
            return Err(refused(StatusCode::FORBIDDEN, "api.quests_closed"));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct QuestInPath {
    quest_id: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    QuestRights::of(db, &member).await?.check_read()?;
    let quests = storage::all_quests(db, &member.guild_id).await?;
    Ok(Json(quests).into_response())
}

/// The quests as `GET /quests` answers them, with what the member may do.
pub async fn shown_to(db: &ADb, member: &InGuild) -> Result<(Value, QuestRights), Failure> {
    let rights = QuestRights::of(db, member).await?;
    rights.check_read()?;
    let quests = storage::all_quests(db, &member.guild_id).await?;
    Ok((json!(quests), rights))
}

/// `POST /quests`: adds a quest, or writes the one whose `id` is sent.
pub async fn save_quest(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    QuestRights::of(&engine.db, &member).await?.check_write()?;
    let written = write_sent(&engine.db, &member.guild_id, body).await;
    // Even after a failure, as the bot does: the write may have gone through.
    forget_server_at_once(&engine, &member.guild_id).await;
    let (status, quest) = written?;
    Ok((status, Json(quest)).into_response())
}

/// Writes the quest `body` describes; `CREATED` tells a new one.
pub async fn write_sent(
    db: &ADb,
    guild_id: &str,
    body: Value,
) -> Result<(StatusCode, ShownQuest), Failure> {
    let id = body.get("id").and_then(Value::as_str);
    let id = id.filter(|id| !id.is_empty());
    let status = if id.is_some() {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    let quest = storage::save(db, guild_id, Definition::read(&body)?, id).await?;
    Ok((status, quest_as_json(quest)))
}

/// `PATCH /quests/{quest_id}`: changes the fields sent, the others stay.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(QuestInPath { quest_id }): Path<QuestInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    QuestRights::of(&engine.db, &member).await?.check_write()?;
    let changed = change_sent(&engine.db, &member.guild_id, &quest_id, body).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(changed?).into_response())
}

async fn change_sent(
    db: &ADb,
    guild_id: &str,
    id: &str,
    body: Value,
) -> Result<ShownQuest, Failure> {
    let mut fields = json!(quest_as_json(storage::find(db, guild_id, id).await?));
    if let (Value::Object(fields), Value::Object(sent)) = (&mut fields, body) {
        fields.extend(sent);
    }
    let quest = storage::save(db, guild_id, Definition::read(&fields)?, Some(id)).await?;
    Ok(quest_as_json(quest))
}

/// `DELETE /quests/{quest_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(QuestInPath { quest_id }): Path<QuestInPath>,
) -> Result<Response, Failure> {
    QuestRights::of(&engine.db, &member).await?.check_delete()?;
    let removed = storage::remove(&engine.db, &member.guild_id, &quest_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    removed?;
    Ok(Json(json!({ "ok": true })).into_response())
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
