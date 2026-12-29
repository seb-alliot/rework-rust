//! How many of each thing a server on the free plan may have (`freeQuota.ts`).
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    language,
    modules::plan::{FREE, opened_plan},
};
use base_database::db::read_column;
use base_web::response::Failure;
use entities_servers::guild;

/// Whether the server is on the free plan, as is one the database doesn't know.
pub async fn is_on(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let owner = (guild::Column::Id, guild_id);
    let plan = read_column::<guild::Entity, String>(db, guild::Column::Plan, owner).await?;
    Ok(plan.is_none_or(|plan| opened_plan(&plan) == FREE))
}

/// The refusal of one thing more, in the server's language. The limit is how the things
/// are named (a key of the bot's texts), and how many the plan allows.
pub async fn over_limit(db: &ADb, guild_id: &str, (named, most): (&str, u64)) -> Failure {
    let lang = language::spoken_on(db, guild_id).await;
    let label = lang.get(named);
    let why = lang
        .get("bot.x10_freequota_limit")
        .replace("{limit}", &most.to_string())
        .replace("{label}", &label);
    Failure::refused(StatusCode::FORBIDDEN, &why)
}
