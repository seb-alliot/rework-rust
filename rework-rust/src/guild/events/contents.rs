//! The questions of a quiz and the challenges of a CTF, written one at a time from
//! the editor of their event. Under way, they can still be corrected, but none is
//! added nor taken off: the players are on them.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::EVENTS;
use crate::formulaires::{WrittenChallenge, WrittenQuestion};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{now, short_id};
use base_web::response::{Failure, refused_by_rule};
use entities_community_life::{
    event::{self, EventStatus, EventType},
    event_ctf_challenge as challenge, event_quiz_question as question,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// An event of the server, whose questions or challenges are written.
pub struct Contents<'a> {
    engine: &'a AEngine,
    member: &'a InGuild,
    event: event::Model,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.event_not_found"))
}

fn refuse_live(status: &EventStatus) -> Result<(), Failure> {
    if *status != EventStatus::Ongoing {
        return Ok(());
    }
    let why = t("dashboard.api_err_conflict");
    Err(Failure::refused(StatusCode::CONFLICT, &why))
}

impl<'a> Contents<'a> {
    /// The event `id`, which must be of that `kind`. Refuses one of another server:
    /// an identifier alone opens nothing.
    pub async fn of(
        engine: &'a AEngine,
        member: &'a InGuild,
        id: &str,
        kind: EventType,
    ) -> Result<Self, Failure> {
        let db = &engine.db;
        Sections::of(db, member, EVENTS).await?;
        let data_id = data_server(db, &member.guild_id).await;
        let event = event::Entity::find_by_id(id)
            .filter(event::Column::GuildId.eq(data_id))
            .filter(event::Column::Kind.eq(kind))
            .one(db)
            .await?;
        Ok(Self {
            engine,
            member,
            event: event.ok_or_else(not_found)?,
        })
    }

    fn db(&self) -> &'a ADb {
        &self.engine.db
    }

    /// Refuses to add or take off what the players are on.
    pub fn check_not_live(&self) -> Result<(), Failure> {
        refuse_live(&self.event.status)
    }

    /// The same for the event as it is now, held until the transaction ends: it doesn't
    /// start meanwhile, and two additions don't take the same place.
    async fn held_not_live(&self) -> Result<DatabaseTransaction, Failure> {
        let transaction = self.db().begin().await?;
        let status: Option<EventStatus> = event::Entity::find_by_id(self.event.id.as_str())
            .select_only()
            .column(event::Column::Status)
            .lock(sea_query::LockType::NoKeyUpdate)
            .into_tuple()
            .one(&transaction)
            .await?;
        refuse_live(&status.ok_or_else(not_found)?)?;
        Ok(transaction)
    }

    /// Adds `written` after the others, in their order, and gives the identifiers
    /// of the new questions.
    pub async fn add_questions(
        &self,
        written: Vec<WrittenQuestion>,
    ) -> Result<Vec<String>, Failure> {
        let transaction = self.held_not_live().await?;
        let last: Option<Option<i32>> = question::Entity::find()
            .select_only()
            .column_as(question::Column::SortOrder.max(), "last")
            .filter(question::Column::EventId.eq(self.event.id.as_str()))
            .into_tuple()
            .one(&transaction)
            .await?;
        let first_place = last.flatten().map_or(0, |last| last + 1);
        let mut ids = Vec::with_capacity(written.len());
        let mut rows = Vec::with_capacity(written.len());
        for (place, written) in (first_place..).zip(written) {
            let id = short_id();
            rows.push(question::ActiveModel {
                id: Set(id.clone()),
                event_id: Set(self.event.id.clone()),
                sort_order: Set(place),
                ..question_row(written)
            });
            ids.push(id);
        }
        if rows.is_empty() {
            return Ok(ids);
        }
        question::Entity::insert_many(rows)
            .exec_without_returning(&transaction)
            .await
            .map_err(refused_by_rule)?;
        transaction.commit().await?;
        self.tell().await;
        Ok(ids)
    }

    pub async fn change_question(&self, id: &str, written: WrittenQuestion) -> Result<(), Failure> {
        let changed = question::Entity::update_many()
            .set(question_row(written))
            .filter(question::Column::Id.eq(id))
            .filter(question::Column::EventId.eq(self.event.id.as_str()))
            .exec(self.db())
            .await?;
        self.changed(changed.rows_affected).await
    }

    pub async fn remove_question(&self, id: &str) -> Result<(), Failure> {
        let transaction = self.held_not_live().await?;
        let removed = question::Entity::delete_many()
            .filter(question::Column::Id.eq(id))
            .filter(question::Column::EventId.eq(self.event.id.as_str()))
            .exec(&transaction)
            .await?;
        transaction.commit().await?;
        self.changed(removed.rows_affected).await
    }

    /// Adds `written` after the others and gives its identifier.
    pub async fn add_challenge(&self, written: WrittenChallenge) -> Result<String, Failure> {
        let transaction = self.held_not_live().await?;
        let last: Option<Option<i32>> = challenge::Entity::find()
            .select_only()
            .column_as(challenge::Column::SortOrder.max(), "last")
            .filter(challenge::Column::EventId.eq(self.event.id.as_str()))
            .into_tuple()
            .one(&transaction)
            .await?;
        let id = short_id();
        let row = challenge::ActiveModel {
            id: Set(id.clone()),
            event_id: Set(self.event.id.clone()),
            sort_order: Set(last.flatten().map_or(0, |last| last + 1)),
            ..challenge_row(written)
        };
        row.insert(&transaction).await.map_err(refused_by_rule)?;
        transaction.commit().await?;
        self.tell().await;
        Ok(id)
    }

    pub async fn change_challenge(
        &self,
        id: &str,
        written: WrittenChallenge,
    ) -> Result<(), Failure> {
        let changed = challenge::Entity::update_many()
            .set(challenge::ActiveModel {
                updated_at: Set(now()),
                ..challenge_row(written)
            })
            .filter(challenge::Column::Id.eq(id))
            .filter(challenge::Column::EventId.eq(self.event.id.as_str()))
            .exec(self.db())
            .await?;
        self.changed(changed.rows_affected).await
    }

    pub async fn remove_challenge(&self, id: &str) -> Result<(), Failure> {
        let transaction = self.held_not_live().await?;
        let removed = challenge::Entity::delete_many()
            .filter(challenge::Column::Id.eq(id))
            .filter(challenge::Column::EventId.eq(self.event.id.as_str()))
            .exec(&transaction)
            .await?;
        transaction.commit().await?;
        self.changed(removed.rows_affected).await
    }

    async fn changed(&self, rows: u64) -> Result<(), Failure> {
        if rows == 0 {
            return Err(not_found());
        }
        self.tell().await;
        Ok(())
    }

    async fn tell(&self) {
        let guild_id = &self.member.guild_id;
        forget_server_at_once(self.engine, guild_id).await;
        tell_pages(guild_id, live_updates::EVENTS);
    }
}

fn question_row(written: WrittenQuestion) -> question::ActiveModel {
    question::ActiveModel {
        text: Set(written.text),
        image_url: Set(written.image_url),
        correct_option_index: Set(i32::try_from(written.right).unwrap_or(0)),
        options: Set(json!(written.options)),
        ..Default::default()
    }
}

fn challenge_row(written: WrittenChallenge) -> challenge::ActiveModel {
    challenge::ActiveModel {
        title: Set(written.title),
        description: Set(written.description),
        flag: Set(written.flag),
        points: Set(written.points),
        role_id_reward: Set(written.role_id),
        xp_reward: Set(written.xp_reward),
        image_url: Set(written.image_url),
        ..Default::default()
    }
}
