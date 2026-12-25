//! Who came, who left, who stays, and the names and pictures the summary shows.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use super::{
    super::rounded,
    UNKNOWN,
    period::{Period, before},
};
use base::common::writing::format::iso_date;
use entities_measures::member_invite as invite;
use entities_servers::member_profile as profile;

const MOST_INVITERS: u64 = 10;
const LATEST_SHOWN: u64 = 20;
/// Without a message for so many days, a member is inactive.
const INACTIVE_DAYS: i64 = 30;
/// Who came less than so many days before the end isn't counted as staying.
const SETTLED_DAYS: i64 = 7;
const DAY_MILLISECONDS: f64 = 86_400_000.0;

/// How members stay on the server.
pub(super) struct Loyalty {
    pub inactive: i64,
    /// In percent, those of the period still there at its end.
    pub retention_rate: i64,
    /// In days, over the members there.
    pub average_stay: i64,
}

pub(super) async fn loyalty(db: &ADb, data_id: &str, period: &Period) -> Result<Loyalty, DbErr> {
    let humans = || {
        profile::Entity::find()
            .select_only()
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::IsBot.eq(false))
    };
    let there = || profile::Column::GuildLeftAt.is_null();
    let silent = Condition::any()
        .add(profile::Column::LastMessageAt.is_null())
        .add(profile::Column::LastMessageAt.lt(before(period.now, INACTIVE_DAYS)));
    let joined = || {
        Condition::all()
            .add(profile::Column::GuildJoinedAt.gte(period.start))
            .add(profile::Column::GuildJoinedAt.lte(before(period.end, SETTLED_DAYS)))
    };
    let still_there = Condition::any()
        .add(there())
        .add(profile::Column::GuildLeftAt.gt(period.end));
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let counts = humans()
        .expr_as(count(Condition::all().add(there()).add(silent)), "inactive")
        .expr_as(count(joined()), "joined")
        .expr_as(count(joined().add(still_there)), "stayed")
        .into_tuple::<(i64, i64, i64)>()
        .one(db);
    let arrivals = humans()
        .column(profile::Column::GuildJoinedAt)
        .filter(there())
        .filter(profile::Column::GuildJoinedAt.is_not_null())
        .into_tuple::<NaiveDateTime>()
        .all(db);
    let (counts, arrivals) = tokio::try_join!(counts, arrivals)?;
    let (inactive, joined, stayed) = counts.unwrap_or_default();
    let days: f64 = arrivals
        .iter()
        .map(|at| (period.now - *at).num_milliseconds() as f64 / DAY_MILLISECONDS)
        .sum();
    Ok(Loyalty {
        inactive,
        retention_rate: if joined > 0 {
            rounded(stayed as f64 / joined as f64 * 100.0) as i64
        } else {
            0
        },
        average_stay: if arrivals.is_empty() {
            0
        } else {
            rounded(days / arrivals.len() as f64) as i64
        },
    })
}

type Named = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    NaiveDateTime,
);

/// The last to come and the last to leave, bots included.
pub(super) struct Movements {
    pub joined: Vec<Value>,
    pub left: Vec<Value>,
}

pub(super) async fn movements(db: &ADb, data_id: &str) -> Result<Movements, DbErr> {
    let latest = |date: profile::Column| {
        profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::GlobalName,
                profile::Column::Username,
                profile::Column::AvatarUrl,
                date,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(date.is_not_null())
            .order_by_desc(date)
            .limit(LATEST_SHOWN)
            .into_tuple::<Named>()
            .all(db)
    };
    let (joined, left) = tokio::try_join!(
        latest(profile::Column::GuildJoinedAt),
        latest(profile::Column::GuildLeftAt),
    )?;
    let shown = |latest: Vec<Named>| {
        latest
            .into_iter()
            .map(|(user_id, display, global, username, picture, date)| {
                let name = display.or(global).or(username);
                json!({
                    "userId": user_id,
                    "name": name.as_deref().unwrap_or(UNKNOWN),
                    "avatarUrl": picture,
                    "date": iso_date(&date),
                })
            })
            .collect()
    };
    Ok(Movements {
        joined: shown(joined),
        left: shown(left),
    })
}

/// Who brought the most newcomers over the period, and how many.
pub(super) async fn top_inviters(
    db: &ADb,
    guild_id: &str,
    period: &Period,
) -> Result<Vec<(String, i64)>, DbErr> {
    invite::Entity::find()
        .select_only()
        .column(invite::Column::InviterId)
        .column_as(invite::Column::InviterId.count(), "brought")
        .filter(invite::Column::GuildId.eq(guild_id))
        .filter(invite::Column::InviterId.is_not_null())
        .filter(invite::Column::JoinedAt.gte(period.start))
        .filter(invite::Column::JoinedAt.lte(period.end))
        .group_by(invite::Column::InviterId)
        .order_by_desc(invite::Column::InviterId.count())
        .limit(MOST_INVITERS)
        .into_tuple()
        .all(db)
        .await
}

type Face = (String, Option<String>, Option<String>, Option<String>);

/// The names and pictures the profiles of the server keep.
pub(super) struct Faces(HashMap<String, (Option<String>, Option<String>)>);

impl Faces {
    pub async fn of(db: &ADb, data_id: &str, user_ids: &[&str]) -> Result<Self, DbErr> {
        if user_ids.is_empty() {
            return Ok(Self(HashMap::new()));
        }
        let wanted: HashSet<&str> = user_ids.iter().copied().collect();
        let known = profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::Username,
                profile::Column::AvatarUrl,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::UserId.is_in(wanted))
            .into_tuple::<Face>()
            .all(db)
            .await?;
        Ok(Self(
            known
                .into_iter()
                .map(|(user_id, display, username, picture)| {
                    (user_id, (display.or(username), picture))
                })
                .collect(),
        ))
    }

    pub fn name(&self, user_id: &str) -> &str {
        self.0
            .get(user_id)
            .and_then(|(name, _)| name.as_deref())
            .unwrap_or(UNKNOWN)
    }

    pub fn picture(&self, user_id: &str) -> Option<&str> {
        self.0.get(user_id)?.1.as_deref()
    }
}
