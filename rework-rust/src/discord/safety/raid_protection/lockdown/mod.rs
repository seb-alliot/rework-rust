//! Channels where nobody can write nor speak for a while, and which are then given back
//! the very permissions they had.
// Bot: lockdownService.ts.
mod saved;

use runique::{prelude::*, sea_orm::TryInsertResult};

use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::changes::Target,
    rights::permissions::{
        ADD_REACTIONS, ADMINISTRATOR, CONNECT, CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS,
        MANAGE_ROLES, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, SPEAK,
    },
    server_content::{
        channel_rules::{self, RuleChange},
        server::{self, Channel, Member, Server, kind},
    },
};
use entities_protection::channel_lockdown::{ActiveModel, Column, Entity, Model};
use saved::Before;

const IN_TEXT: u128 = SEND_MESSAGES
    | SEND_MESSAGES_IN_THREADS
    | CREATE_PUBLIC_THREADS
    | CREATE_PRIVATE_THREADS
    | ADD_REACTIONS;
const IN_VOICE: u128 = CONNECT | SPEAK | SEND_MESSAGES | ADD_REACTIONS;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    Closed,
    Already,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Opened,
    /// The channel is no more, or was no longer closed.
    Gone,
    Failed,
}

/// Neither a category, whose permissions its channels may not follow, nor a thread.
pub fn can_be_closed(channel: &Channel) -> bool {
    channel.kind != kind::CATEGORY && !channel.is_thread()
}

fn closed_in(channel: &Channel) -> u128 {
    if matches!(channel.kind, kind::VOICE | kind::STAGE) {
        IN_VOICE
    } else {
        IN_TEXT
    }
}

/// The channels closed on the server, in the order they were.
pub async fn closed_ids(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    search!(Entity => GuildId eq guild_id, asc LockedAt)
        .into_select()
        .select_only()
        .column(Column::ChannelId)
        .into_tuple()
        .all(db)
        .await
}

async fn forget(db: &ADb, record: Model) {
    let (guild_id, channel_id) = (record.guild_id.clone(), record.channel_id.clone());
    if let Err(error) = record.delete(db).await {
        tracing::error!(%error, guild_id, channel_id, "fin de verrouillage non enregistrée");
    }
}

/// A server as it is now, with the bot in it.
pub struct Place {
    pub server: Server,
    bot: Member,
}

impl Place {
    pub async fn read(guild_id: &str) -> Result<Self, DiscordError> {
        let bot_id = server::bot_id().await?;
        let (server, bot) = tokio::try_join!(
            server::ask_server(guild_id),
            server::ask_member(guild_id, &bot_id),
        )?;
        let both = server.zip(bot);
        let (server, bot) = both.ok_or(DiscordError::Refused(404))?;
        Ok(Self { server, bot })
    }

    /// Takes from everybody what lets them write or speak in the channel.
    pub async fn close(
        &self,
        db: &ADb,
        channel: &Channel,
        user_id: &str,
        reason: Option<&str>,
    ) -> Result<Closing, DbErr> {
        let guild_id = self.server.id();
        let may = |permission| self.server.allows(&channel.id, &self.bot, permission);
        if !may(MANAGE_ROLES) {
            return Ok(Closing::Failed);
        }
        // Discord lets a bot change only the permissions it has itself in the channel.
        let wanted = closed_in(channel);
        let known = saved::NAMES.iter().map(|(_, bit)| *bit);
        let taken = known
            .filter(|bit| wanted & bit != 0 && may(*bit))
            .fold(0, |taken, bit| taken | bit);
        if taken == 0 {
            return Ok(Closing::Failed);
        }

        let of_everyone = Before::of(channel.rule_of(guild_id), taken);
        let is_admin = self.server.grants(&self.bot, ADMINISTRATOR);
        let of_bot = (!is_admin).then(|| Before::of(channel.rule_of(self.bot.id()), taken));
        // Written before anything is changed: a bot that stops halfway can still open the
        // channel again.
        let row = ActiveModel {
            guild_id: Set(guild_id.to_string()),
            channel_id: Set(channel.id.clone()),
            everyone_was: Set(as_json(&of_everyone)?),
            bot_was: Set(of_bot.as_ref().map(as_json).transpose()?),
            reason: Set(reason.map(str::to_string)),
            locked_by_id: Set(user_id.to_string()),
            locked_at: Set(now()),
        };
        let written = Entity::insert_many([row])
            .on_conflict_do_nothing_on([Column::GuildId, Column::ChannelId])
            .exec_without_returning(db)
            .await?;
        if !matches!(written, TryInsertResult::Inserted(rows) if rows > 0) {
            return Ok(Closing::Already);
        }

        let reason = match reason {
            Some(reason) => format!("Lockdown : {reason}"),
            None => "Lockdown".to_string(),
        };
        let done = self.take(channel, taken, of_bot.is_some(), &reason).await;
        let Err(error) = done else {
            return Ok(Closing::Closed);
        };
        let channel_id = channel.id.as_str();
        tracing::error!(%error, guild_id, channel_id, "salon non verrouillé");
        self.open(db, channel_id).await?;
        Ok(Closing::Failed)
    }

    async fn take(
        &self,
        channel: &Channel,
        taken: u128,
        keeps_its_own: bool,
        reason: &str,
    ) -> Result<(), DiscordError> {
        // The bot first: what everybody loses would reach it too, and it couldn't open the
        // channel again.
        if keeps_its_own {
            let own = RuleChange {
                allow: taken,
                ..RuleChange::default()
            };
            self.change(channel, Target::Member(self.bot.id()), own, reason)
                .await?;
        }
        let closed = RuleChange {
            deny: taken,
            ..RuleChange::default()
        };
        let everyone = Target::Role(self.server.id());
        self.change(channel, everyone, closed, reason).await
    }

    async fn change(
        &self,
        channel: &Channel,
        target: Target<'_>,
        change: RuleChange,
        reason: &str,
    ) -> Result<(), DiscordError> {
        let now = channel.rule_of(target.id());
        channel_rules::change(&channel.id, target, now, change, reason).await
    }

    /// Gives the channel back what it said before.
    pub async fn open(&self, db: &ADb, channel_id: &str) -> Result<Opening, DbErr> {
        let guild_id = self.server.id();
        let record = search!(Entity => GuildId eq guild_id, ChannelId eq channel_id)
            .first(db)
            .await?;
        let Some(record) = record else {
            return Ok(Opening::Gone);
        };
        let channel = self.server.channel(channel_id);
        let Some(channel) = channel.filter(|channel| can_be_closed(channel)) else {
            forget(db, record).await;
            return Ok(Opening::Gone);
        };
        let of_everyone = from_json(&record.everyone_was)?;
        let of_bot = record.bot_was.as_ref().map(from_json).transpose()?;
        if let Err(error) = self.give_back(channel, &of_everyone, of_bot.as_ref()).await {
            tracing::error!(%error, guild_id, channel_id, "salon non déverrouillé");
            return Ok(Opening::Failed);
        }
        forget(db, record).await;
        Ok(Opening::Opened)
    }

    async fn give_back(
        &self,
        channel: &Channel,
        of_everyone: &Before,
        of_bot: Option<&Before>,
    ) -> Result<(), DiscordError> {
        let everyone = Target::Role(self.server.id());
        self.restore(channel, everyone, of_everyone).await?;
        if let Some(before) = of_bot {
            let bot = Target::Member(self.bot.id());
            self.restore(channel, bot, before).await?;
        }
        Ok(())
    }

    async fn restore(
        &self,
        channel: &Channel,
        target: Target<'_>,
        before: &Before,
    ) -> Result<(), DiscordError> {
        const REASON: &str = "Fin du lockdown";

        let change = before.restoring();
        // A rule left empty goes: the channel follows its category again.
        if change.over(channel.rule_of(target.id())) == (0, 0) {
            return channel_rules::remove(&channel.id, target.id(), REASON).await;
        }
        self.change(channel, target, change, REASON).await
    }
}

fn as_json(before: &Before) -> Result<serde_json::Value, DbErr> {
    serde_json::to_value(before).map_err(|error| DbErr::Json(error.to_string()))
}

fn from_json(kept: &serde_json::Value) -> Result<Before, DbErr> {
    Before::deserialize(kept).map_err(|error| DbErr::Json(error.to_string()))
}
