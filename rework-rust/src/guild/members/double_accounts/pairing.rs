//! Linking two accounts as one member's and undoing it, from a detection or
//! from the sheet of a member, and `/members/{user_id}/link`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::ConnectionTrait,
};

use super::{
    MemberInPath,
    decisions::{self, Decision, Server},
};
use crate::formulaires::usual_reason;
use base_database::db::{create_or_change, now, set_if_present};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, succeeded},
};
use base_writing::{
    format::{is_discord_id, iso_date},
    sent_values::text,
};
use entities_sanctions::linked_account::{
    ActiveModel, Column, Entity, LinkedAccountStatus, LinkedAccountType, Model,
};
use guild_clans::one_clan::align;
use guild_core::{access::InGuild, language, network::data_server};
use guild_moderation::applied_sanctions::linked_accounts::catch_up;
use member_notifications::sending::{self, Kind, Notice, Severity};

/// Where a member reads their linked accounts.
const PROFILE: &str = "/profile";

/// Two different accounts, the smaller identifier first: a link is saved one
/// way only.
pub struct Pair {
    first: String,
    second: String,
}

impl Pair {
    /// `None` for an account and itself.
    pub fn of(account: &str, other: &str) -> Option<Self> {
        let (first, second) = match account.cmp(other) {
            std::cmp::Ordering::Equal => return None,
            std::cmp::Ordering::Less => (account, other),
            std::cmp::Ordering::Greater => (other, account),
        };
        Some(Self {
            first: first.to_string(),
            second: second.to_string(),
        })
    }

    pub fn accounts(&self) -> [&str; 2] {
        [&self.first, &self.second]
    }
}

pub struct Linking<'a> {
    pub pair: &'a Pair,
    pub kind: LinkedAccountType,
    pub reason: &'a str,
    /// What led to the link; the one already saved is kept without it.
    pub metadata: Option<Value>,
}

/// The accounts of a new link, as the bot is told of them.
/// Saves the link as confirmed by `linked_by`, `None` when nobody had to. [`tell_linked`]
/// follows, once it is saved for good.
pub async fn write_link<C: ConnectionTrait>(
    db: &C,
    linked_by: Option<&str>,
    data_id: &str,
    linking: Linking<'_>,
) -> Result<Model, DbErr> {
    write(
        db,
        linked_by,
        data_id,
        linking,
        LinkedAccountStatus::Validated,
    )
    .await
}

async fn write<C: ConnectionTrait>(
    db: &C,
    linked_by: Option<&str>,
    data_id: &str,
    linking: Linking<'_>,
    status: LinkedAccountStatus,
) -> Result<Model, DbErr> {
    let [first, second] = linking.pair.accounts();
    let link = ActiveModel {
        guild_id: Set(data_id.to_string()),
        user1_id: Set(first.to_string()),
        user2_id: Set(second.to_string()),
        kind: Set(linking.kind),
        status: Set(status),
        reason: Set(Some(linking.reason.to_string())),
        linked_by_user_id: Set(linked_by.map(str::to_string)),
        metadata: set_if_present(linking.metadata.map(Some)),
        ..Default::default()
    };
    let key = [Column::GuildId, Column::User1Id, Column::User2Id];
    create_or_change(db, link, &key).await
}

/// Tells both accounts they are linked, and lets the bot learn from who confirmed it and
/// give them the same clan.
pub async fn tell_linked(db: &ADb, server: Server<'_>, linked_by: Option<&str>, pair: &Pair) {
    let [first, second] = pair.accounts();
    let Server {
        own: guild_id,
        data: data_id,
    } = server;

    // A link somebody confirmed confirms the detections waiting on these accounts.
    if let Some(moderator_id) = linked_by {
        let accounts = [first, second];
        decisions::label_samples(db, server, &accounts, Decision::Confirmed, moderator_id).await;
    }

    let lang = language::chosen(db, guild_id).await;
    let title = lang.get("bot.y4_altAccountService_linked_title");
    let message = lang.get("bot.y4_altAccountService_linked_body");
    let told = Told {
        kind: &sending::ACCOUNTS_LINKED,
        title: &title,
        message: &message,
        severity: Severity::Success,
        actor_id: linked_by,
    };
    tell_both(db, guild_id, pair, told).await;

    // The clan and the sanctions of one follow the other: Discord is asked a few times for
    // it.
    let (db, guild_id, data_id) = (db.clone(), guild_id.to_string(), data_id.to_string());
    let accounts = [first.to_string(), second.to_string()];
    tokio::spawn(async move {
        if let Err(error) = align(&db, &guild_id, &accounts[0], &accounts[1]).await {
            tracing::error!(?error, guild_id, "clans des comptes liés non alignés");
        }
        catch_up(&db, &guild_id, &data_id, &[&accounts[0], &accounts[1]]).await;
    });
}

/// Removes the link between the two accounts and tells them. `false` when
/// they weren't linked.
pub async fn unlink(db: &ADb, guild_id: &str, data_id: &str, pair: &Pair) -> Result<bool, DbErr> {
    let [first, second] = pair.accounts();
    let removed = Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::User1Id.eq(first))
        .filter(Column::User2Id.eq(second))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Ok(false);
    }
    let lang = language::chosen(db, guild_id).await;
    let title = lang.get("bot.y4_altAccountService_unlinked_title");
    let message = lang.get("bot.y4_altAccountService_unlinked_body");
    let told = Told {
        kind: &sending::ACCOUNTS_UNLINKED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        actor_id: None,
    };
    tell_both(db, guild_id, pair, told).await;
    Ok(true)
}

/// What each account of a pair is told. `{user}` in the message stands for
/// the other account.
struct Told<'a> {
    kind: &'static Kind,
    title: &'a str,
    message: &'a str,
    severity: Severity,
    actor_id: Option<&'a str>,
}

/// A notification that can't be sent doesn't undo what it tells.
async fn tell_both(db: &ADb, guild_id: &str, pair: &Pair, told: Told<'_>) {
    let [first, second] = pair.accounts();
    let tell = async |account: &str, other: &str| {
        let notice = Notice {
            guild_id,
            user_id: account,
            kind: told.kind,
            title: told.title,
            message: &told.message.replace("{user}", other),
            severity: told.severity,
            link: Some(PROFILE),
            actor_id: told.actor_id,
            data: None,
        };
        if let Err(error) = sending::send(db, notice).await {
            tracing::warn!(%error, account, "compte non prévenu de sa liaison");
        }
    };
    tokio::join!(tell(first, second), tell(second, first));
}

/// The link a member says there is, left to the staff. One already confirmed stays so: the
/// sanctions of one account would stop following the other otherwise.
pub async fn ask_for_link(
    engine: &AEngine,
    guild_id: &str,
    asked_by: &str,
    linking: Linking<'_>,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();
    let [first, second] = linking.pair.accounts();
    let confirmed = search!(Entity =>
        GuildId eq data_id, User1Id eq first, User2Id eq second,
        Status eq LinkedAccountStatus::Validated);
    if confirmed.count(db).await? > 0 {
        return Ok(());
    }
    let pending = LinkedAccountStatus::Pending;
    write(&**db, Some(asked_by), data_id, linking, pending).await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// Closes the request of a link the staff refused; what was already decided stays.
pub async fn refuse_link(engine: &AEngine, guild_id: &str, pair: &Pair) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let [first, second] = pair.accounts();
    let refused = ActiveModel {
        status: Set(LinkedAccountStatus::Rejected),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(refused)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::User1Id.eq(first))
        .filter(Column::User2Id.eq(second))
        .filter(Column::Status.eq(LinkedAccountStatus::Pending))
        .exec(&**db)
        .await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// [`unlink`] for the staff.
pub async fn unlink_by_hand(engine: &AEngine, guild_id: &str, pair: &Pair) -> Result<bool, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let was_linked = unlink(db, guild_id, &data_id, pair).await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(was_linked)
}

#[derive(Deserialize)]
pub struct PairInPath {
    user_id: String,
    target_id: String,
}

/// The identifier the members page sends: it marks some with `!`.
fn without_mark(user_id: &str) -> &str {
    user_id.strip_prefix('!').unwrap_or(user_id)
}

/// Who said so by hand, and when: what a manual link keeps beside its reason.
pub fn said_by_hand(user_id: &str) -> Value {
    json!({ "linkedBy": user_id, "at": iso_date(&now()) })
}

/// Links the two accounts for `linked_by`, of the staff, and tells everybody.
pub async fn link_by_hand(
    engine: &AEngine,
    guild_id: &str,
    linked_by: &str,
    linking: Linking<'_>,
) -> Result<Model, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let pair = linking.pair;
    let link = write_link(db, Some(linked_by), &data_id, linking).await?;
    let server = Server {
        own: guild_id,
        data: &data_id,
    };
    tell_linked(db, server, Some(linked_by), pair).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(link)
}

/// `POST /members/{user_id}/link`: `{ targetAccountId, reason? }`, for the
/// administrators.
pub async fn link_member(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let account = without_mark(&user_id);
    let other = text(body.get("targetAccountId"));
    let usual_reason = usual_reason();
    let reason = match text(body.get("reason")) {
        "" => &usual_reason,
        given => given,
    };
    if other.is_empty() {
        return Err(Failure::wrong("api.link_target_missing"));
    }
    let Some(pair) = Pair::of(account, other) else {
        return Err(Failure::wrong("api.link_same_account"));
    };
    if !is_discord_id(account) || !is_discord_id(other) {
        return Err(Failure::wrong("api.member_id_invalid"));
    }

    let metadata = json!({
        "linkedBy": member.session.user_id,
        "source": "dashboard",
        "at": iso_date(&now()),
    });
    let linking = Linking {
        pair: &pair,
        kind: LinkedAccountType::Manual,
        reason,
        metadata: Some(metadata),
    };
    link_by_hand(&engine, &member.guild_id, &member.session.user_id, linking).await?;
    Ok(succeeded())
}

/// `DELETE /members/{user_id}/link/{target_id}`, for the administrators.
pub async fn unlink_member(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PairInPath { user_id, target_id }): Path<PairInPath>,
) -> Result<Response, Failure> {
    if let Some(pair) = Pair::of(without_mark(&user_id), &target_id) {
        unlink_by_hand(&engine, &member.guild_id, &pair).await?;
    }
    Ok(succeeded())
}
