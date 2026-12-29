//! The code an account shares: the server that enters it on its first subscription gets
//! the trial, and a discount.
use runique::{prelude::*, utils::aliases::ADb};

use super::offers::REFERRAL_DISCOUNT;
use base_database::db::{now, read_column};
use base_security::crypto::random_bytes;
use entities_kotbo_admin::{billing_trial as trial, referral_code as referral};

const PREFIX: &str = "KOTBO-";
/// Without O, 0, I, 1, S nor 5, easily taken for one another.
const LETTERS: &[u8; 30] = b"ABCDEFGHJKLMNPQRTUVWXYZ2346789";
const LENGTH: usize = 6;
const TRIES: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Referral {
    code: String,
    discount_percent: i64,
    /// The servers whose trial really started with it.
    referred: u64,
}

/// The code of `user_id`, made the first time it is asked for.
pub async fn of_account(db: &ADb, user_id: &str) -> Result<Referral, DbErr> {
    let code = own_code(db, user_id).await?;
    let used = code.as_str();
    let referred = search!(trial::Entity => ReferralCode eq used, SubscriptionId not_null)
        .count(db)
        .await?;
    Ok(Referral {
        code,
        discount_percent: REFERRAL_DISCOUNT,
        referred,
    })
}

async fn own_code(db: &ADb, user_id: &str) -> Result<String, DbErr> {
    for _ in 0..TRIES {
        let owner = (referral::Column::DiscordUserId, user_id);
        let known = read_column::<referral::Entity, String>(db, referral::Column::Code, owner);
        if let Some(code) = known.await? {
            return Ok(code);
        }
        // Skipped when the code is taken, or when another tab just made one: the next
        // turn tells which.
        referral::Entity::insert_many([referral::ActiveModel {
            code: Set(drawn_code()?),
            discord_user_id: Set(user_id.to_string()),
            created_at: Set(now()),
        }])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    }
    Err(DbErr::Custom(
        "aucun code de parrainage libre après plusieurs essais".to_string(),
    ))
}

fn drawn_code() -> Result<String, DbErr> {
    let no_chance = || DbErr::Custom("aucun aléa pour un code de parrainage".to_string());
    let mut code = PREFIX.to_string();
    while code.len() < PREFIX.len() + LENGTH {
        let [drawn] = random_bytes::<1>().ok_or_else(no_chance)?;
        // The last values would favour the first letters.
        if drawn < 240 {
            code.push(char::from(LETTERS[usize::from(drawn) % LETTERS.len()]));
        }
    }
    Ok(code)
}
