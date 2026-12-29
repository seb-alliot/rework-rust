//! What a server asks a model with: its plan, the key its module uses, and what that key
//! may still do this hour and this month.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{hourly_limit, refused};
use crate::{
    choices::{self, KOTBO, OFF},
    providers::ANTHROPIC,
};
use base_security::secret_box;
use base_settings::text as setting;
use base_web::response::Failure;
use entities_settings::{
    guild_ai_key as saved_key,
    guild_ai_usage::{ActiveModel, Column, Entity as Usage},
};
use guild_core::free_plan;

/// A key opened for one request.
pub struct Access {
    pub(super) provider: String,
    pub(super) key: String,
    /// The one the server chose; none for Anthropic, whose model Kotbo picks.
    pub(super) model: Option<String>,
}

impl Access {
    /// Opens the key the module `name` uses on the server, and counts the request. Refused
    /// in `lang`, the language of the page that asks.
    pub async fn open(
        engine: &AEngine,
        guild_id: &str,
        name: &str,
        lang: Lang,
    ) -> Result<Self, Failure> {
        let db = &engine.db;
        if free_plan::is_on(db, guild_id).await? {
            return Err(refused(lang, "bot.tkai_err_plan"));
        }
        let choice = choices::of_module(db, guild_id, name).await?;
        if choice == OFF {
            return Err(refused(lang, "bot.ai_err_module_off"));
        }
        let saved = if choice == KOTBO {
            None
        } else {
            // A key chosen then lost isn't replaced by that of Kotbo without a word:
            // someone else would pay.
            let saved = search!(saved_key::Entity => Id eq choice.as_str(), GuildId eq guild_id)
                .first(db)
                .await?;
            let saved = saved.and_then(|saved| {
                let key = secret_box::open(&saved.key_enc).filter(|key| !key.is_empty())?;
                Some((saved, key))
            });
            Some(saved.ok_or_else(|| refused(lang, "bot.tkai_err_key_invalid"))?)
        };
        let (saved, key) = match saved {
            Some((saved, key)) => (Some(saved), key),
            None => {
                let key = setting("ANTHROPIC_API_KEY");
                let key = key.ok_or_else(|| refused(lang, "bot.tkai_err_unconfigured"))?;
                (None, key)
            }
        };
        count_request(engine, guild_id, name, saved.as_ref(), lang).await?;
        Ok(match saved {
            Some(saved) => Self {
                provider: saved.provider,
                key,
                model: saved.model,
            },
            None => Self {
                provider: ANTHROPIC.to_string(),
                key,
                model: None,
            },
        })
    }
}

/// Counts the request, and refuses it over the limits of the key `saved`, or over those of
/// Kotbo's without one.
async fn count_request(
    engine: &AEngine,
    guild_id: &str,
    name: &str,
    saved: Option<&saved_key::Model>,
    lang: Lang,
) -> Result<(), Failure> {
    let over = |key: &str, most: i64| {
        let why = lang.get(key).replace("{max}", &most.to_string());
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    };
    let (counted_as, hourly) = match saved {
        Some(saved) => (saved.id.clone(), i64::from(saved.hourly_limit)),
        None => (
            format!("{KOTBO}:{name}"),
            i64::from(choices::kotbo_hourly(name)),
        ),
    };
    let counted_as = format!("ai:{guild_id}:{counted_as}");
    if !hourly_limit::is_allowed(engine, &counted_as, hourly).await {
        return Err(over("bot.tkai_err_rate", hourly));
    }
    let key_ref = saved.map_or(KOTBO, |saved| saved.id.as_str());
    let used = count_in_month(&engine.db, guild_id, key_ref).await?;
    let monthly = saved.map_or(0, |saved| saved.monthly_limit);
    if monthly != 0 && used > monthly {
        return Err(over("bot.ai_err_month", i64::from(monthly)));
    }
    Ok(())
}

/// One more request this month with the key `key_ref`; gives how many there are.
async fn count_in_month(db: &ADb, guild_id: &str, key_ref: &str) -> Result<i32, DbErr> {
    // Here only: at the head of the file its methods would hide those of the numbers.
    use sea_query::{ExprTrait, OnConflict};

    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        key_ref: Set(key_ref.to_string()),
        month_key: Set(Utc::now().format("%Y-%m").to_string()),
        count: Set(1),
    };
    let one_more = Expr::col((Usage, Column::Count)).add(1);
    let counted = Usage::insert(row)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::KeyRef, Column::MonthKey])
                .value(Column::Count, one_more)
                .to_owned(),
        )
        .exec_with_returning(db)
        .await?;
    Ok(counted.count)
}
