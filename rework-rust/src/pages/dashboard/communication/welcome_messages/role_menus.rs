//! The menus of roles a message of the thread may carry.
use runique::{prelude::*, utils::aliases::ADb};

use entities_community_life::reaction_role_menu as menu;
use entities_servers::welcome_thread_step as step;
use tools::forms::form_choices::Choice;

/// The menus of roles of the server, and the one each message carries.
#[derive(Default)]
pub struct RoleMenus {
    pub offered: Vec<Choice>,
    pub by_step: HashMap<String, String>,
}

/// Those of the server, the latest first.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Vec<Choice>, DbErr> {
    let menus = search!(menu::Entity => GuildId eq guild_id, desc CreatedAt)
        .into_select()
        .select_only()
        .columns([menu::Column::Id, menu::Column::Title])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    let choice = |(id, name)| Choice { id, name };
    Ok(menus.into_iter().map(choice).collect())
}

/// The menu each message of the thread carries, by the message.
async fn by_step(db: &ADb, guild_id: &str) -> Result<HashMap<String, String>, DbErr> {
    let carried = search!(step::Entity => GuildId eq guild_id, RoleMenuId not_null)
        .into_select()
        .select_only()
        .columns([step::Column::Id, step::Column::RoleMenuId])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    Ok(carried.into_iter().collect())
}

impl RoleMenus {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let (offered, by_step) = tokio::try_join!(of_server(db, guild_id), by_step(db, guild_id))?;
        Ok(Self { offered, by_step })
    }
}
