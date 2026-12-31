//! The published menus as the bot finds them: by a click, a role or a message.
use runique::prelude::{serde_json::Value, *};

use super::sent_menu::{ADD_ONLY, EXCLUSIVE, button_mode, menu_mode};
use entities_community_life::reaction_role_menu::{Column, Entity, Model};

pub async fn menu_named(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await
}

/// The menu published in the message.
pub async fn menu_under(
    db: &ADb,
    guild_id: &str,
    message_id: &str,
) -> Result<Option<Model>, DbErr> {
    search!(Entity => MessageId eq message_id, GuildId eq guild_id)
        .first(db)
        .await
}

/// The menus of the server with a button of the role.
pub async fn menus_giving(db: &ADb, guild_id: &str, role_id: &str) -> Result<Vec<Model>, DbErr> {
    let mut menus = search!(Entity => GuildId eq guild_id).all(db).await?;
    menus.retain(|menu| role_ids(menu).any(|id| id == role_id));
    Ok(menus)
}

/// Forgets the messages deleted on Discord, and gives the menus they were of: the dashboard
/// then offers to publish these again, and their numbers aren't written any more.
pub async fn forget_messages(
    db: &ADb,
    guild_id: &str,
    message_ids: Vec<String>,
) -> Result<Vec<Model>, DbErr> {
    Entity::update_many()
        .col_expr(Column::MessageId, Expr::value(None::<String>))
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::MessageId.is_in(message_ids))
        .exec_with_returning(db)
        .await
}

fn options(menu: &Model) -> impl Iterator<Item = &Value> {
    menu.options.as_array().into_iter().flatten()
}

/// The roles of the buttons, in their order; one of two buttons comes twice.
pub fn role_ids(menu: &Model) -> impl Iterator<Item = &str> {
    options(menu).filter_map(|option| option["roleId"].as_str())
}

/// The button clicked. Its place tells apart two buttons of the same role; the oldest
/// messages don't say it, and the menu may have changed since: the first button of the
/// role is then taken.
pub fn clicked<'a>(menu: &'a Model, role_id: &str, place: Option<usize>) -> Option<&'a Value> {
    let is_of_role = |option: &&Value| option["roleId"].as_str() == Some(role_id);
    let at_place = place.and_then(|place| options(menu).nth(place));
    at_place
        .filter(is_of_role)
        .or_else(|| options(menu).find(is_of_role))
}

/// What the first button of the role says.
pub fn label_of<'a>(menu: &'a Model, role_id: &str) -> Option<&'a str> {
    let label = clicked(menu, role_id, None)?["label"].as_str();
    label.filter(|label| !label.is_empty())
}

/// Whether a member has one role of the menu at a time.
pub fn is_exclusive(menu: &Model) -> bool {
    menu_mode(Some(&menu.button_mode)) == EXCLUSIVE
}

/// Whether the button only gives its role, and never takes it back.
pub fn only_gives(menu: &Model, option: &Value) -> bool {
    let own = button_mode(option["mode"].as_str());
    let mode = own.unwrap_or_else(|| menu_mode(Some(&menu.button_mode)));
    !is_exclusive(menu) && mode == ADD_ONLY
}
