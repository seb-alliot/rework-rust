//! `DELETE /economy/dungeons/{dungeon_id}/first-clear`: forgets who finished a
//! dungeon first, for the next one to win the prize. The first keeps theirs.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::ActiveValue::Unchanged;

use crate::{enter, record_write};
use base::common::web::response::Failure;
use entities_games::rpg_dungeon::{ActiveModel, Entity};
use guild_core::{access::InGuild, language, network::data_server};

#[derive(Deserialize)]
pub struct DungeonInPath {
    dungeon_id: String,
}

pub async fn forget(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(DungeonInPath { dungeon_id }): Path<DungeonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let dungeon = Entity::find_by_id(dungeon_id.as_str()).one(db).await?;
    let refusal = match &dungeon {
        None => Some((StatusCode::NOT_FOUND, "bot.x5_dungeon_not_found")),
        Some(dungeon) if dungeon.guild_id != data_id => {
            Some((StatusCode::FORBIDDEN, "bot.x5_dungeon_other_guild"))
        }
        Some(_) => None,
    };
    if let Some((status, why)) = refusal {
        let lang = language::chosen(db, &member.guild_id).await;
        return Err(Failure::refused(status, &lang.get(why)));
    }
    let open = ActiveModel {
        id: Unchanged(dungeon_id),
        first_clear_user_id: Set(None),
        first_clear_at: Set(None),
        ..Default::default()
    };
    let dungeon = open.update(db).await?;

    let action = "Remise en jeu du premier vainqueur de donjon";
    record_write(&engine, &member, "Manuel", action, &dungeon.name).await;
    Ok(Json(json!({ "success": true })).into_response())
}
