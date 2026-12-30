//! The points members lose when they stop being active.
//!
//! `GET /ranked/decay/preview` tells what the next pass would take, without writing
//! anything; [`pass`] runs it.
pub mod pass;

use runique::chrono::{NaiveDate, TimeDelta, Utc};
use runique::prelude::*;
use runique::sea_orm::{Condition, DerivePartialModel};

use super::{
    Doing, enter,
    ladder::{self, Tier},
};
use base_database::ranked_settings;
use base_web::response::Failure;
use entities_progression::{
    ranked_config,
    ranked_member::{Column, Entity},
};
use guild_core::{access::Own, network::data_server_of};

/// The members read at most, those with the most points first.
const MOST_READ: u64 = 1000;
const MOST_SHOWN: usize = 25;
/// No pass bills more days than this at once.
const MOST_DAYS: i64 = 365;
/// What a server that never opened the ranking follows.
const USUAL_GRACE_DAYS: i64 = 3;
const USUAL_POINTS_A_DAY: i64 = 25;

/// What the pass looks at in a member.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Member {
    user_id: String,
    rp: i32,
    last_active_date: Option<String>,
    last_decay_date: Option<String>,
}

/// How inactivity costs points on a server.
struct Rules {
    grace_days: i64,
    points_a_day: i64,
    /// The share of their points a member loses each day, 0 to 1.
    share_a_day: f64,
    /// Nobody goes under these points.
    floor: i64,
}

impl Rules {
    fn of(settings: Option<&ranked_config::Model>, tiers: &[Tier]) -> Self {
        let Some(settings) = settings else {
            return Self {
                grace_days: USUAL_GRACE_DAYS,
                points_a_day: USUAL_POINTS_A_DAY,
                share_a_day: 0.0,
                floor: 0,
            };
        };
        Self {
            grace_days: Ord::max(0, i64::from(settings.decay_grace_days)),
            points_a_day: Ord::max(0, i64::from(settings.decay_rp_per_day)),
            share_a_day: settings.decay_percent_per_day.clamp(0.0, 1.0),
            floor: ladder::floor_of(settings.decay_floor_tier_key.as_deref(), tiers),
        }
    }

    /// Nothing to take when both the flat loss and the share are 0.
    fn take_points(&self) -> bool {
        self.points_a_day > 0 || self.share_a_day > 0.0
    }
}

/// The day as the rows write it: compared as texts, they are in order.
fn day_key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// The members of the server a pass looks at: away longer than spared, with points to
/// lose.
fn away(data_id: &str, today: NaiveDate, rules: &Rules) -> Select<Entity> {
    let last_spared = day_key(today - TimeDelta::days(rules.grace_days));
    let inactive = Condition::any()
        .add(Column::LastActiveDate.is_null())
        .add(Column::LastActiveDate.lt(last_spared));
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Rp.gt(rules.floor))
        .filter(inactive)
}

pub(super) fn day_in(key: Option<&str>) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key?, "%Y-%m-%d").ok()
}

/// What a pass leaves a member, and the days it bills.
struct Bill {
    kept: i64,
    days: i64,
}

/// What `days` of inactivity leave of `points`, the days of grace included.
fn after_inactivity(points: i64, days: i64, rules: &Rules) -> Bill {
    let days = Ord::min(MOST_DAYS, days - rules.grace_days);
    if days <= 0 || points <= rules.floor {
        return Bill {
            kept: points,
            days: 0,
        };
    }
    let mut left = points;
    let mut billed = 0;
    for _ in 0..days {
        let lost = rules.points_a_day + (left as f64 * rules.share_a_day).floor() as i64;
        if lost <= 0 {
            break;
        }
        left = Ord::max(rules.floor, left - lost);
        billed += 1;
        if left <= rules.floor {
            break;
        }
    }
    Bill {
        kept: left,
        days: billed,
    }
}

/// What today's pass bills a member. Days already billed aren't billed again, and a
/// first pass only bills one day.
fn after_pass(
    points: i32,
    last_active: Option<&str>,
    last_billed: Option<&str>,
    today: NaiveDate,
    rules: &Rules,
) -> Bill {
    let points = Ord::max(0, i64::from(points));
    let nothing = Bill {
        kept: points,
        days: 0,
    };
    let Some(last_active) = day_in(last_active) else {
        return nothing;
    };
    let inactive = (today - last_active).num_days();
    let due = Ord::max(0, inactive - rules.grace_days);
    let billable = match day_in(last_billed) {
        Some(billed) if (today - billed).num_days() <= 0 => return nothing,
        Some(billed) => Ord::min((today - billed).num_days(), due),
        None => Ord::min(1, due),
    };
    if billable <= 0 {
        return nothing;
    }
    after_inactivity(points, billable + rules.grace_days, rules)
}

/// What a member would lose.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample<'a> {
    pub user_id: &'a str,
    pub rp: i32,
    pub new_rp: i64,
    pub lost: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecayAnswer<'a> {
    pub affected: usize,
    pub rp_lost: i64,
    pub samples: Vec<Sample<'a>>,
}

/// `GET /ranked/decay/preview`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let settings = ranked_settings::settings(db, &data_id).await?;
    let tiers = ladder::in_force(settings.as_ref());
    let rules = Rules::of(settings.as_ref(), &tiers);
    let today = Utc::now().date_naive();
    let members = away(&data_id, today, &rules)
        .order_by_desc(Column::Rp)
        .limit(MOST_READ)
        .into_partial_model::<Member>()
        .all(db)
        .await?;

    let mut affected = 0;
    let mut points_lost = 0;
    let mut samples: Vec<Sample> = Vec::new();
    for member in members.iter().filter(|_| rules.take_points()) {
        let last_active = member.last_active_date.as_deref();
        let last_billed = member.last_decay_date.as_deref();
        let Bill { kept, .. } = after_pass(member.rp, last_active, last_billed, today, &rules);
        let lost = i64::from(member.rp) - kept;
        if lost <= 0 {
            continue;
        }
        affected += 1;
        points_lost += lost;
        if samples.len() < MOST_SHOWN {
            samples.push(Sample {
                user_id: &member.user_id,
                rp: member.rp,
                new_rp: kept,
                lost,
            });
        }
    }

    Ok(Json(DecayAnswer {
        affected,
        rp_lost: points_lost,
        samples,
    })
    .into_response())
}
