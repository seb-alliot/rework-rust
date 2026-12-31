//! The members among the players of an event, and what they score there.
use runique::{
    aliases::ADb,
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait, sea_query::ExprTrait},
};

use base_database::{
    data_server::{data_server, data_server_of},
    db::{create_or_change, now},
};
use base_discord::server_content::server::Member;
use base_discord_people::{identities::account_avatar, present_members::usual_picture};
use entities_community_life::event_participant as participant;
use entities_servers::member_profile as profile;

const PICTURE: u16 = 256;

/// Where the events of a server are kept, and the profiles its network shares.
pub struct Servers {
    profiles: String,
    events: String,
}

impl Servers {
    pub async fn of(db: &ADb, guild_id: &str) -> Self {
        Self {
            profiles: data_server(db, guild_id).await,
            events: data_server_of(db, guild_id, participant::Entity).await,
        }
    }
}

/// The member among the players of the event, held until the end of the transaction. The
/// line hangs on their profile of the same server, written first; the one the network
/// shares is kept up to date too.
pub async fn sign_up(
    transaction: &DatabaseTransaction,
    servers: &Servers,
    event_id: &str,
    member: &Member,
) -> Result<participant::Model, DbErr> {
    let user_id = member.id();
    let tag = member.user.tag();
    let picture = account_avatar(&member.user, PICTURE).unwrap_or_else(|| usual_picture(user_id));
    let known = |guild_id: &str| profile::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        user_tag: Set(Some(tag.clone())),
        username: Set(Some(member.user.username.clone())),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(Some(picture.clone())),
        ..Default::default()
    };
    let key = [profile::Column::GuildId, profile::Column::UserId];
    create_or_change(transaction, known(&servers.profiles), &key).await?;
    if servers.events != servers.profiles {
        create_or_change(transaction, known(&servers.events), &key).await?;
    }
    let player = participant::ActiveModel {
        event_id: Set(event_id.to_string()),
        user_id: Set(user_id.to_string()),
        guild_id: Set(servers.events.clone()),
        user_tag: Set(Some(tag)),
        username: Set(Some(member.user.username.clone())),
        ..Default::default()
    };
    let key = [participant::Column::EventId, participant::Column::UserId];
    create_or_change(transaction, player, &key).await
}

/// Adds `points` to a player.
pub async fn add_points<C: ConnectionTrait>(
    db: &C,
    player_id: &str,
    points: i32,
) -> Result<(), DbErr> {
    let score = participant::Column::Score;
    participant::Entity::update_many()
        .col_expr(score, Expr::col(score).add(points))
        .col_expr(participant::Column::LastSolveAt, Expr::value(now()))
        .filter(participant::Column::Id.eq(player_id))
        .exec(db)
        .await?;
    Ok(())
}

/// One more day opened, or one more egg found; gives how many the member has now.
pub async fn count_one_more(
    db: &ADb,
    guild_id: &str,
    event_id: &str,
    member: &Member,
) -> Result<i32, DbErr> {
    let servers = Servers::of(db, guild_id).await;
    let transaction = db.begin().await?;
    let player = sign_up(&transaction, &servers, event_id, member).await?;
    add_points(&transaction, &player.id, 1).await?;
    transaction.commit().await?;
    // Held since it was read: nobody else counted meanwhile.
    Ok(player.score + 1)
}
