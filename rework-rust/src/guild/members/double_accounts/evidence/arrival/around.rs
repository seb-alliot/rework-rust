//! What is known around the arrival of the members asked about, read at once for them all.
use runique::chrono::TimeDelta;
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use super::{CREATED_CLOSE, JOINED_CLOSE, MOST_NAMES};
use crate::double_accounts::evidence::{
    Suspect,
    cross_server::{self, Partner},
};
use entities_measures::member_invite as arrival;
use entities_protection::invite_approval_request as approval;
use entities_servers::member_profile::{Column, Entity};

pub struct Arrival {
    pub code: Option<String>,
    pub inviter_id: Option<String>,
}

pub type Dated = Vec<(String, NaiveDateTime)>;

/// What is known around the arrival of the members asked about.
pub struct Around {
    /// The arrivals of each, the latest first.
    pub arrivals: HashMap<String, Vec<Arrival>>,
    /// How many members came by each link.
    pub uses: HashMap<String, i64>,
    /// Who asked for each link the staff approved: the bot made it for them.
    pub askers: HashMap<String, String>,
    pub bots: HashSet<String>,
    pub created: Dated,
    pub joined: Dated,
    /// The latest to join, with their username.
    pub names: Vec<(String, String)>,
    pub elsewhere: HashMap<String, Vec<Partner>>,
}

impl Around {
    pub async fn of(
        db: &ADb,
        guild_id: &str,
        data_id: &str,
        suspects: &[Suspect],
    ) -> Result<Self, DbErr> {
        let user_ids: Vec<&str> = suspects.iter().map(|suspect| &*suspect.user_id).collect();
        let created = suspects.iter().filter_map(|who| who.account_created_at);
        let joined = suspects.iter().filter_map(|who| who.guild_joined_at);
        let (rows, created, joined, names, elsewhere) = tokio::try_join!(
            arrivals_of(db, guild_id, &user_ids),
            close_to(
                db,
                data_id,
                Column::AccountCreatedAt,
                created,
                CREATED_CLOSE
            ),
            close_to(db, data_id, Column::GuildJoinedAt, joined, JOINED_CLOSE),
            latest_names(db, data_id),
            cross_server::partners(db, guild_id, &user_ids),
        )?;

        let mut arrivals: HashMap<String, Vec<Arrival>> = HashMap::new();
        for (user_id, code, inviter_id) in rows {
            let arrival = Arrival { code, inviter_id };
            arrivals.entry(user_id).or_default().push(arrival);
        }
        let latest = || arrivals.values().filter_map(|all| all.first());
        let codes: HashSet<&str> = latest().filter_map(|one| one.code.as_deref()).collect();
        let inviters: HashSet<&str> = latest()
            .filter_map(|one| one.inviter_id.as_deref())
            .collect();
        let (uses, askers, bots) = tokio::try_join!(
            uses_of(db, guild_id, &codes),
            askers_of(db, guild_id, &codes),
            bots_among(db, data_id, inviters),
        )?;
        Ok(Self {
            uses,
            askers,
            bots,
            arrivals,
            created,
            joined,
            names,
            elsewhere: elsewhere.unwrap_or_default(),
        })
    }
}

async fn arrivals_of(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<Vec<(String, Option<String>, Option<String>)>, DbErr> {
    arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::UserId.is_in(user_ids.iter().copied()))
        .order_by_desc(arrival::Column::JoinedAt)
        .select_only()
        .columns([
            arrival::Column::UserId,
            arrival::Column::InviteCode,
            arrival::Column::InviterId,
        ])
        .into_tuple()
        .all(db)
        .await
}

/// The members whose date in `column` is within `margin` of one of `dates`.
async fn close_to(
    db: &ADb,
    data_id: &str,
    column: Column,
    dates: impl Iterator<Item = NaiveDateTime>,
    margin: TimeDelta,
) -> Result<Dated, DbErr> {
    let close = dates.fold(Condition::any(), |close, date| {
        close.add(column.between(date - margin, date + margin))
    });
    if close.is_empty() {
        return Ok(Vec::new());
    }
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(close)
        .select_only()
        .columns([Column::UserId, column])
        .into_tuple()
        .all(db)
        .await
}

/// One more than compared: each is compared to the others.
async fn latest_names(db: &ADb, data_id: &str) -> Result<Vec<(String, String)>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Username.is_not_null())
        .order_by_desc(Column::GuildJoinedAt)
        .limit(MOST_NAMES as u64 + 1)
        .select_only()
        .columns([Column::UserId, Column::Username])
        .into_tuple()
        .all(db)
        .await
}

async fn uses_of(
    db: &ADb,
    guild_id: &str,
    codes: &HashSet<&str>,
) -> Result<HashMap<String, i64>, DbErr> {
    if codes.is_empty() {
        return Ok(HashMap::new());
    }
    let uses: Vec<(String, i64)> = arrival::Entity::find()
        .select_only()
        .column(arrival::Column::InviteCode)
        .column_as(arrival::Column::Id.count(), "uses")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::InviteCode.is_in(codes.iter().copied()))
        .group_by(arrival::Column::InviteCode)
        .into_tuple()
        .all(db)
        .await?;
    Ok(uses.into_iter().collect())
}

async fn askers_of(
    db: &ADb,
    guild_id: &str,
    codes: &HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    const APPROVED: &str = "APPROVED";

    if codes.is_empty() {
        return Ok(HashMap::new());
    }
    let asked: Vec<(String, String)> = approval::Entity::find()
        .filter(approval::Column::GuildId.eq(guild_id))
        .filter(approval::Column::Status.eq(APPROVED))
        .filter(approval::Column::ApprovedInviteCode.is_in(codes.iter().copied()))
        .select_only()
        .columns([
            approval::Column::ApprovedInviteCode,
            approval::Column::CreatorId,
        ])
        .into_tuple()
        .all(db)
        .await?;
    Ok(asked.into_iter().collect())
}

/// The bots among `user_ids`.
pub async fn bots_among(
    db: &ADb,
    data_id: &str,
    user_ids: HashSet<&str>,
) -> Result<HashSet<String>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashSet::new());
    }
    let bots: Vec<String> = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(user_ids))
        .filter(Column::IsBot.eq(true))
        .select_only()
        .column(Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(bots.into_iter().collect())
}
