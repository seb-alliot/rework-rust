//! `DELETE /economy/dungeons/{dungeon_id}/first-clear`: forgets who finished a
//! dungeon first, for the next one to win the prize. The first keeps theirs.
use runique::prelude::*;
use runique::sea_orm::ActiveValue::Unchanged;

use crate::{answer_of, enter, record_write};
use base_database::db::read_column;
use base_web::response::Failure;
use entities_games::rpg_dungeon::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, language, network::data_server_of};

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
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let id = (Column::Id, dungeon_id.as_str());
    let owner = read_column::<Entity, String>(db, Column::GuildId, id).await?;
    let refusal = match &owner {
        None => Some((StatusCode::NOT_FOUND, "bot.x5_dungeon_not_found")),
        Some(owner) if *owner != data_id => {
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
    Ok(answer_of("success", true))
}
