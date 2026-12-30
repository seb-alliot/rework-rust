//! What closes the bot everywhere: its maintenance, and who is banned from it. Kept in
//! memory, as every interaction asks for them.
use std::sync::{PoisonError, RwLock};

use runique::prelude::*;

use base_database::db::read_column;
use entities_kotbo_admin::{bot_global_config, global_blacklist};

const REFRESH_PERIOD: Duration = Duration::from_secs(60);
const MAINTENANCE: &str = "MAINTENANCE_MODE";

#[derive(Default)]
struct Flags {
    is_closed: bool,
    banned: HashSet<String>,
}

static FLAGS: LazyLock<RwLock<Flags>> = LazyLock::new(RwLock::default);

/// Whether the bot is closed for maintenance.
pub fn is_closed() -> bool {
    FLAGS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .is_closed
}

pub fn is_banned(user_id: &str) -> bool {
    FLAGS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .banned
        .contains(user_id)
}

/// Reads them now, then every minute. What can't be read stays as it was.
pub async fn keep_read(db: ADb) {
    refresh(&db).await;
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(REFRESH_PERIOD).await;
            refresh(&db).await;
        }
    });
}

async fn refresh(db: &ADb) {
    match read(db).await {
        Ok(flags) => *FLAGS.write().unwrap_or_else(PoisonError::into_inner) = flags,
        Err(error) => tracing::warn!(%error, "maintenance et liste noire non relues"),
    }
}

async fn read(db: &ADb) -> Result<Flags, DbErr> {
    use bot_global_config::{Column, Entity};

    let maintenance = read_column::<Entity, String>(db, Column::Value, (Column::Key, MAINTENANCE));
    let banned = global_blacklist::Entity::find()
        .select_only()
        .column(global_blacklist::Column::UserId)
        .into_tuple::<String>()
        .all(db);
    let (maintenance, banned) = tokio::try_join!(maintenance, banned)?;
    Ok(Flags {
        is_closed: maintenance.as_deref() == Some("true"),
        banned: banned.into_iter().collect(),
    })
}
