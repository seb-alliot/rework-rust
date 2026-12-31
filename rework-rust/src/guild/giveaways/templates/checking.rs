//! What a template must respect before it is written.
use runique::{
    db::sql_dialect::like_pattern,
    prelude::*,
    sea_orm::{ActiveValue, Condition, DatabaseTransaction, DerivePartialModel},
};

use super::not_written;
use base_web::response::Failure;
use entities_community_life::{
    giveaway_config_preset as preset,
    giveaway_template::{ActiveModel, Column, Entity},
};
use entities_games::rpg_item as item;

/// What a template being changed already had.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(super) struct Before {
    pub id: String,
    rpg_item_id: Option<String>,
    preset_id: Option<String>,
}

/// Refuses an item the server can't give, a saved configuration of another
/// server and a name already taken. `before` is the template being changed: what
/// it already had isn't checked again.
pub(super) async fn check(
    transaction: &DatabaseTransaction,
    data_id: &str,
    item_data_id: &str,
    template: &ActiveModel,
    before: Option<&Before>,
) -> Result<(), Failure> {
    let item_id = chosen(&template.rpg_item_id);
    let had = before.and_then(|before| before.rpg_item_id.as_deref());
    let new_item = item_id.filter(|id| had != Some(*id));
    if let Some(item_id) = new_item {
        let given_here = Condition::any()
            .add(item::Column::GuildId.is_null())
            .add(item::Column::GuildId.eq(item_data_id));
        let known = item::Entity::find_by_id(item_id)
            .filter(given_here)
            .count(transaction)
            .await
            .map_err(not_written)?;
        if known == 0 {
            return Err(Failure::wrong("api.giveaway_template_item_unknown"));
        }
    }
    let preset_id = chosen(&template.preset_id);
    let had = before.and_then(|before| before.preset_id.as_deref());
    let new_preset = preset_id.filter(|id| had != Some(*id));
    if let Some(preset_id) = new_preset {
        let known = search!(preset::Entity => Id eq preset_id, GuildId eq data_id)
            .into_select()
            .count(transaction)
            .await
            .map_err(not_written)?;
        if known == 0 {
            return Err(Failure::wrong("api.giveaway_template_preset_unknown"));
        }
    }
    let name: &String = template.name.as_ref();
    let mut same_name = search!(Entity => GuildId eq data_id)
        .filter(Column::Name.ilike(like_pattern("", name, "")));
    if let Some(before) = before {
        same_name = same_name.filter(Column::Id.ne(before.id.as_str()));
    }
    let same_name = same_name
        .into_select()
        .count(transaction)
        .await
        .map_err(not_written)?;
    if same_name > 0 {
        return Err(Failure::wrong("api.giveaway_template_name_taken"));
    }
    Ok(())
}

fn chosen(value: &ActiveValue<Option<String>>) -> Option<&str> {
    match value {
        Set(value) => value.as_deref(),
        _ => None,
    }
}
