//! `POST /ranked/decay/run`: today's pass, without waiting for the bot's. Only the
//! prestige points go down: the experience, and the levels with it, never do.
use runique::{
    chrono::{NaiveDate, Utc},
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};
use sea_query::OnConflict;

use super::{Bill, Doing, Rules, after_pass, away, enter, ladder};
use crate::{
    ladder::Tier,
    tier_roles::{catch_up::pause_after, on_member::TierRoles},
};
use base_database::{db::now, ranked_settings};
use base_web::response::Failure;
use base_writing::format::day_key;
use entities_progression::{
    ranked_config,
    ranked_member::{ActiveModel, Column, Entity, Model},
    ranked_rp_log as movement,
};
use guild_core::{access::Own, network::data_server_of};

const MEMBERS_AT_ONCE: u64 = 500;

/// What the pass did.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassAnswer {
    pub guild_id: String,
    pub scanned: usize,
    pub affected: usize,
    pub rp_lost: i64,
    pub demoted: usize,
}

pub async fn run(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let mut pass = Pass::run(db, &member.guild_id, &data_id).await?;
    let answer = std::mem::take(&mut pass.answer);
    let (engine, guild_id) = (engine.clone(), member.guild_id.clone());
    tokio::spawn(async move { pass.lower_roles(&engine.db, &guild_id).await });
    Ok(Json(answer).into_response())
}

/// Today's pass on a server, once the points are taken.
#[derive(Default)]
pub struct Pass {
    answer: PassAnswer,
    settings: Option<ranked_config::Model>,
    /// Who changed tier, and to which one.
    demoted: Vec<(String, String)>,
}

impl Pass {
    pub async fn run(db: &ADb, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        let mut pass = Self::default();
        pass.answer.guild_id = guild_id.to_string();
        let settings = ranked_settings::settings(db, data_id).await?;
        pass.settings = settings.filter(|settings| settings.enabled && settings.decay_enabled);
        let Some(settings) = &pass.settings else {
            return Ok(pass);
        };
        let tiers = ladder::in_force(Some(settings));
        let rules = Rules::of(Some(settings), &tiers);
        if !rules.take_points() {
            return Ok(pass);
        }

        let today = Utc::now().date_naive();
        let mut after = String::new();
        let answer = &mut pass.answer;
        loop {
            let batch = Batch::bill(db, data_id, &after, today, &rules, &tiers).await?;
            let Some(last) = batch.last_id else {
                break;
            };
            after = last;
            answer.scanned += batch.scanned;
            answer.affected += batch.affected;
            answer.rp_lost += batch.points_lost;
            pass.demoted.extend(batch.demoted);
            if (batch.scanned as u64) < MEMBERS_AT_ONCE {
                break;
            }
        }
        answer.demoted = pass.demoted.len();
        if answer.affected > 0 {
            tracing::info!(
                guild_id,
                affected = answer.affected,
                rp_lost = answer.rp_lost,
                demoted = answer.demoted,
                "perte de points pour inactivité"
            );
        }
        Ok(pass)
    }

    /// The roles follow, without a word: nobody needs to be told of a fall.
    pub async fn lower_roles(&self, db: &ADb, guild_id: &str) {
        if self.demoted.is_empty() {
            return;
        }
        let roles = match TierRoles::given(db, guild_id, self.settings.as_ref()).await {
            Ok(Some(roles)) => roles,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(%error, guild_id, "rôles de palier illisibles");
                return;
            }
        };
        for (user_id, tier_key) in &self.demoted {
            let outcome = roles.give_or_log(guild_id, user_id, tier_key).await;
            tokio::time::sleep(pause_after(outcome)).await;
        }
    }
}

/// Some of the members, billed.
#[derive(Default)]
struct Batch {
    last_id: Option<String>,
    scanned: usize,
    affected: usize,
    points_lost: i64,
    /// Who changed tier, and to which one.
    demoted: Vec<(String, String)>,
}

impl Batch {
    /// Bills the members after the row `after` that today's pass hasn't seen. Their rows
    /// are held: points won meanwhile wait, and aren't written over.
    async fn bill(
        db: &ADb,
        data_id: &str,
        after: &str,
        today: NaiveDate,
        rules: &Rules,
        tiers: &[Tier],
    ) -> Result<Self, DbErr> {
        let today_key = day_key(today);
        // Said apart: a day compared with none is neither the same nor another.
        let not_billed = Condition::any()
            .add(Column::LastDecayDate.is_null())
            .add(Column::LastDecayDate.ne(today_key.as_str()));
        let transaction = db.begin().await?;
        let members = away(data_id, today, rules)
            .filter(not_billed)
            .filter(Column::Id.gt(after))
            .order_by_asc(Column::Id)
            .limit(MEMBERS_AT_ONCE)
            .lock_exclusive()
            .all(&transaction)
            .await?;
        let mut batch = Self {
            last_id: members.last().map(|member| member.id.clone()),
            scanned: members.len(),
            ..Self::default()
        };

        let mut spared: Vec<String> = Vec::new();
        let mut rows: Vec<ActiveModel> = Vec::new();
        let mut movements: Vec<movement::ActiveModel> = Vec::new();
        for member in members {
            let last_active = member.last_active_date.as_deref();
            let last_billed = member.last_decay_date.as_deref();
            let bill = after_pass(member.rp, last_active, last_billed, today, rules);
            let lost = i64::from(member.rp) - bill.kept;
            if lost <= 0 {
                spared.push(member.id);
                continue;
            }
            batch.affected += 1;
            batch.points_lost += lost;
            let before = ladder::place_on_ladder(i64::from(member.rp), tiers).tier;
            let tier = ladder::place_on_ladder(bill.kept, tiers).tier;
            if tier.key != before.key {
                let moved = (member.user_id.clone(), tier.key.clone());
                batch.demoted.push(moved);
            }
            movements.push(movement_of(&member, &bill, lost));
            rows.push(lowered(member, &bill, before, tier, &today_key));
        }
        write(&transaction, rows, movements).await?;
        // Seen too: they would else be looked at again at each pass of the day.
        if !spared.is_empty() {
            Entity::update_many()
                .set(ActiveModel {
                    last_decay_date: Set(Some(today_key)),
                    updated_at: Set(now()),
                    ..Default::default()
                })
                .filter(Column::Id.is_in(spared))
                .exec(&transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(batch)
    }
}

/// The line of a member who loses points.
fn lowered(member: Model, bill: &Bill, before: &Tier, tier: &Tier, today: &str) -> ActiveModel {
    let previous = if tier.key == before.key {
        member.previous_tier_key
    } else {
        Some(before.key.clone())
    };
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(member.guild_id),
        user_id: Set(member.user_id),
        // Less than what the column held.
        rp: Set(bill.kept as i32),
        tier_key: Set(tier.key.clone()),
        previous_tier_key: Set(previous),
        last_decay_date: Set(Some(today.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    }
}

fn movement_of(member: &Model, bill: &Bill, lost: i64) -> movement::ActiveModel {
    movement::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(member.guild_id.clone()),
        user_id: Set(member.user_id.clone()),
        delta: Set(-lost as i32),
        rp_after: Set(bill.kept as i32),
        source: Set("decay".to_string()),
        detail: Set(Some(format!("{}d", bill.days))),
        created_at: Set(now()),
    }
}

/// All the lines in one statement: they exist, and are held.
async fn write(
    transaction: &runique::sea_orm::DatabaseTransaction,
    rows: Vec<ActiveModel>,
    movements: Vec<movement::ActiveModel>,
) -> Result<(), DbErr> {
    if rows.is_empty() {
        return Ok(());
    }
    Entity::insert_many(rows)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId])
                .update_columns([
                    Column::Rp,
                    Column::TierKey,
                    Column::PreviousTierKey,
                    Column::LastDecayDate,
                    Column::UpdatedAt,
                ])
                .to_owned(),
        )
        .exec_without_returning(transaction)
        .await?;
    movement::Entity::insert_many(movements)
        .exec_without_returning(transaction)
        .await?;
    Ok(())
}
