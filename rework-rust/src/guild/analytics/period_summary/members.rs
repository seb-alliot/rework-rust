//! Who came, who left, who stays, and the names and pictures the summary shows.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, ExprTrait};
use sea_query::{Asterisk, Func};

use super::{
    super::rounded,
    UNKNOWN,
    period::{Period, before},
};
use base_writing::format::iso_date;
use entities_measures::member_invite as invite;
use entities_servers::member_profile as profile;

const MOST_INVITERS: u64 = 10;
const LATEST_SHOWN: u64 = 20;
/// Without a message for so many days, a member is inactive.
const INACTIVE_DAYS: i64 = 30;
/// Who came less than so many days before the end isn't counted as staying.
const SETTLED_DAYS: i64 = 7;
const DAY_SECONDS: f64 = 86_400.0;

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
    // From the milliseconds the period is read at to those of each arrival.
    let stay = Func::cust("date_part").args([
        Expr::val("epoch"),
        Expr::val(period.now).sub(Expr::col(profile::Column::GuildJoinedAt)),
    ]);
    let arrived = || {
        Condition::all()
            .add(there())
            .add(profile::Column::GuildJoinedAt.is_not_null())
    };
    let counts = humans()
        .expr_as(count(Condition::all().add(there()).add(silent)), "inactive")
        .expr_as(count(joined()), "joined")
        .expr_as(count(joined().add(still_there)), "stayed")
        .expr_as(count(arrived()), "arrived")
        .expr_as(
            Func::sum(Expr::expr(stay)).filter(arrived()),
            "seconds_stayed",
        )
        .into_tuple::<(i64, i64, i64, i64, Option<f64>)>()
        .one(db)
        .await?;
    let (inactive, joined, stayed, arrived, seconds) = counts.unwrap_or_default();
    Ok(Loyalty {
        inactive,
        retention_rate: if joined > 0 {
            rounded(stayed as f64 / joined as f64 * 100.0) as i64
        } else {
            0
        },
        average_stay: if arrived == 0 {
            0
        } else {
            rounded(seconds.unwrap_or(0.0) / DAY_SECONDS / arrived as f64) as i64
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
    pub joined: Vec<MemberMoved>,
    pub left: Vec<MemberMoved>,
}

/// Who came or left, and when.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberMoved {
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub date: String,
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
                MemberMoved {
                    user_id,
                    name: name.unwrap_or_else(|| UNKNOWN.to_string()),
                    avatar_url: picture,
                    date: iso_date(&date),
                }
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
