//! What a quest gives besides coins, experience and points: XP, a role, an
//! item, an entry in a giveaway, a message. One that fails doesn't keep the
//! others back, nor undoes a quest already paid.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{Counted, Quest};
use crate::{
    belongings::give_item,
    levels::xp::{self, Given},
    silent_role_gifts,
};
use base_database::{data_server::data_server, db::now};
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::{channels, server},
};
use entities_community_life::giveaway;
use guild_quests::rules::{Reward, read_rewards};

/// Shown in the audit log of the server.
const REASON: &str = "Récompense de quête";

/// A reward that wasn't given, and why.
type NotGiven = Box<dyn std::error::Error + Send + Sync>;

/// `channel_id` is where the member completed the quest.
pub(super) async fn give(
    counted: &Counted<'_>,
    quest: &Quest,
    user_id: &str,
    channel_id: Option<&str>,
) {
    let rewards = quest.rewards.as_ref().map(read_rewards).unwrap_or_default();
    for reward in rewards {
        if let Err(error) = give_one(counted, quest, user_id, channel_id, reward).await {
            let guild_id = counted.guild_id;
            tracing::error!(%error, guild_id, user_id, quest = %quest.name, "récompense de quête non versée");
        }
    }
}

async fn give_one(
    counted: &Counted<'_>,
    quest: &Quest,
    user_id: &str,
    channel_id: Option<&str>,
    reward: Reward,
) -> Result<(), NotGiven> {
    let Counted {
        engine,
        guild_id,
        data_id,
        ..
    } = *counted;
    let db = &engine.db;
    match reward {
        Reward::LevelXp { amount } => {
            let given = Given {
                channel_id,
                by_quest: true,
                ..Given::default()
            };
            xp::give(engine, guild_id, user_id, i64::from(amount), given).await?;
        }
        Reward::Role {
            role_id,
            duration_hours,
        } => {
            silent_role_gifts::give(engine, guild_id, user_id, &role_id, duration_hours, REASON)
                .await
                .map_err(|error| error.to_string())?;
        }
        Reward::Item { item_id, quantity } => {
            // Written by hand on the quest: an item of another server never passes.
            if !give_item(db, data_id, user_id, &item_id, quantity).await? {
                return Err(format!("objet {item_id} introuvable").into());
            }
        }
        Reward::GiveawayEntry { giveaway_id } => {
            enter_giveaway(counted, user_id, &giveaway_id).await?;
        }
        Reward::Message {
            content,
            channel_id,
        } => {
            let text = content
                .replace("{user}", &format!("<@{user_id}>"))
                .replace("{quest}", &quest.name)
                .replace("{target}", &quest.target.to_string());
            // Free text: only the member rewarded can be notified.
            let message = Message::text(text).notifying(Mentions::of_member(user_id));
            tell(guild_id, user_id, channel_id.as_deref(), message).await?;
        }
    }
    tracing::debug!(data_id, user_id, "récompense de quête versée");
    Ok(())
}

/// Enters the member in a giveaway still open, once.
async fn enter_giveaway(
    counted: &Counted<'_>,
    user_id: &str,
    giveaway_id: &str,
) -> Result<(), DbErr> {
    let db = &counted.engine.db;
    let data_id = data_server(db, counted.guild_id).await;
    let transaction = db.begin().await?;
    let entered: Option<Option<Vec<String>>> = search!(giveaway::Entity =>
        Id eq giveaway_id, GuildId eq data_id, Ended eq false)
    .into_select()
    .select_only()
    .column(giveaway::Column::Participants)
    .lock_exclusive()
    .into_tuple()
    .one(&transaction)
    .await?;
    let Some(entered) = entered else {
        return Ok(());
    };
    let mut entered = entered.unwrap_or_default();
    if entered.iter().any(|known| known == user_id) {
        return Ok(());
    }
    entered.push(user_id.to_string());
    giveaway::Entity::update_many()
        .set(giveaway::ActiveModel {
            participants: Set(Some(entered)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(giveaway::Column::Id.eq(giveaway_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await
}

/// In the channel chosen, or to the member alone.
async fn tell(
    guild_id: &str,
    user_id: &str,
    channel_id: Option<&str>,
    message: Message,
) -> Result<(), NotGiven> {
    if let Some(channel_id) = channel_id {
        if channels::to_write_in(guild_id, channel_id).await?.is_some() {
            messages::post(channel_id, &message).await?;
        }
        return Ok(());
    }
    let server = server::server(guild_id).await?;
    let name = server
        .as_ref()
        .as_ref()
        .map_or(guild_id, |server| server.name.as_str());
    // Most members who refuse private messages: nothing to repair.
    if let Err(refusal) = messages::tell(user_id, message, name).await {
        tracing::debug!(%refusal, user_id, "message de quête refusé par le membre");
    }
    Ok(())
}
