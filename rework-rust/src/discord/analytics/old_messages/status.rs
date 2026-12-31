//! How far the messages from before the bot counted them were read, kept with the server in
//! the form both bots and the dashboard read. What was counted is written with it, all at
//! once: stopped anywhere, the bot starts again without counting a message twice.
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use crate::waiting::{self, Waiting};
use base_database::db::now;
use base_writing::{format::iso_date, sent_values::cut_text};
use discord_shared::checks::failures::Failed;
use entities_servers::guild::{ActiveModel, Column, Entity};
use guild_core::hold_server;

const LONGEST_ERROR: usize = 500;

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum State {
    #[default]
    NotStarted,
    Pending,
    InProgress,
    Completed,
    Failed,
    Skipped,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Status {
    #[serde(rename = "status")]
    pub state: State,
    /// Only the messages before it are read: the others are counted as they come.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutoff: Option<String>,
    /// The last message counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// The same for the conversations, read in the order they were held: when it was sent,
    /// then which one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processed_messages: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_messages: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indexed_words: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Status {
    /// `None` for one nobody can read.
    pub fn read(kept: Option<Value>) -> Option<Self> {
        serde_json::from_value(kept?).ok()
    }

    pub fn ended(self, state: State) -> Self {
        Self {
            state,
            completed_at: Some(iso_date(&now())),
            ..self
        }
    }

    /// Whether nobody went on since.
    fn is_where(&self, other: &Self) -> bool {
        self.state == other.state
            && self.cursor == other.cursor
            && self.cursor_at == other.cursor_at
            && self.cursor_id == other.cursor_id
            && self.cutoff == other.cutoff
    }
}

/// What the old messages are read for.
#[derive(Clone, Copy, Debug)]
pub enum Purpose {
    Content,
    Conversations,
    Words,
}

impl Purpose {
    pub fn column(self) -> Column {
        match self {
            Self::Content => Column::ContentStatsBackfillStatus,
            Self::Conversations => Column::ConversationStatsBackfillStatus,
            Self::Words => Column::WordStatsBackfillStatus,
        }
    }

    fn change(self, status: &Status) -> ActiveModel {
        let written = Set(Some(json!(status)));
        match self {
            Self::Content => ActiveModel {
                content_stats_backfill_status: written,
                ..<ActiveModel as Default>::default()
            },
            Self::Conversations => ActiveModel {
                conversation_stats_backfill_status: written,
                ..<ActiveModel as Default>::default()
            },
            Self::Words => ActiveModel {
                word_stats_backfill_status: written,
                ..<ActiveModel as Default>::default()
            },
        }
    }
}

/// The reading of the old messages of one server.
pub struct Reading<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    pub purpose: Purpose,
    pub status: Status,
}

impl Reading<'_> {
    /// Goes on to `next`, with what was `counted` on the way. `false`, and nothing is
    /// written, when someone else went on meanwhile.
    pub async fn move_to(&mut self, next: Status, counted: Waiting) -> Result<bool, DbErr> {
        let _turn = waiting::turn().await;
        let transaction = self.db.begin().await?;
        waiting::write_apart(&transaction, counted).await?;
        // Last, as the server is held until the end.
        hold_server(&transaction, self.guild_id).await?;
        let there = self.there(&transaction).await?;
        if !there.is_where(&self.status) {
            transaction.rollback().await?;
            return Ok(false);
        }
        let change = self.purpose.change(&next);
        guild_core::save(&transaction, self.guild_id, change).await?;
        transaction.commit().await?;
        self.status = next;
        Ok(true)
    }

    async fn there(&self, transaction: &DatabaseTransaction) -> Result<Status, DbErr> {
        let kept = Entity::find_by_id(self.guild_id)
            .select_only()
            .column(self.purpose.column())
            .into_tuple::<Option<Value>>()
            .one(transaction)
            .await?;
        Ok(Status::read(kept.flatten()).unwrap_or_default())
    }

    /// Says why it stopped; how far it went is kept.
    pub async fn fail(&mut self, failure: &Failed) {
        let guild_id = self.guild_id;
        tracing::error!(%failure, guild_id, "lecture des anciens messages interrompue");
        let mut next = self.status.clone().ended(State::Failed);
        next.error = Some(cut_text(failure.told(), LONGEST_ERROR).to_string());
        if let Err(error) = self.move_to(next, Waiting::default()).await {
            tracing::warn!(%error, guild_id, "état de la lecture non enregistré");
        }
    }
}
