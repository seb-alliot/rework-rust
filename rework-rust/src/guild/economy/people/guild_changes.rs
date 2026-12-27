//! `PATCH` and `DELETE /economy/guilds/{rpg_guild_id}`, and its `/members`:
//! what the staff corrects in a guild its players founded. In the game only
//! its leader may touch it, who may be gone.
use runique::prelude::serde_json::Value;
use runique::{db::sql_dialect::like_pattern, prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, DerivePartialModel};

use crate::{
    answer_of, enter, formulaires::PlayerGuild, record_write, refused, refused_by_bot,
    refused_by_form,
};
use base_database::{db::now, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use entities_games::{
    rpg_guild::{ActiveModel, Column, Entity},
    rpg_profile as player,
};
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct GuildInPath {
    rpg_guild_id: String,
}

#[derive(Deserialize)]
pub struct MemberInPath {
    rpg_guild_id: String,
    user_id: String,
}

/// A guild as it stands before a change.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Founded {
    id: String,
    guild_id: String,
    name: String,
    owner_id: String,
    treasury: i32,
}

async fn find(db: &ADb, member: &InGuild, data_id: &str, id: &str) -> Result<Founded, Failure> {
    let guild = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .into_partial_model()
        .one(db)
        .await?;
    match guild {
        Some(guild) => Ok(guild),
        None => {
            let why = "x5_rpgguildadm_not_found";
            Err(refused_by_bot(db, member, StatusCode::NOT_FOUND, why, &[]).await)
        }
    }
}

/// The name `sent` for `guild`, once nobody else on the server uses it.
async fn checked_name(
    db: &ADb,
    member: &InGuild,
    guild: &Founded,
    sent: &Value,
) -> Result<String, Failure> {
    const WRONG: StatusCode = StatusCode::BAD_REQUEST;

    let name = match PlayerGuild::name_in(sent) {
        Ok(name) => name,
        Err(refusal) => return Err(refused_by_form(db, member, &refusal).await),
    };
    if name.to_lowercase() != guild.name.to_lowercase() {
        let twin = Entity::find()
            .select_only()
            .column(Column::Name)
            .filter(Column::GuildId.eq(guild.guild_id.as_str()))
            .filter(Column::Name.ilike(like_pattern("", name, "")))
            .filter(Column::Id.ne(guild.id.as_str()))
            .into_tuple::<String>()
            .one(db)
            .await?;
        if let Some(twin) = twin {
            let values = [("name", twin.as_str())];
            let why = "rpg_err_guild_name_taken";
            return Err(refused_by_bot(db, member, WRONG, why, &values).await);
        }
    }
    Ok(name.to_string())
}

/// What `sent` changes in `guild`.
async fn read_changes(
    db: &ADb,
    member: &InGuild,
    guild: &Founded,
    sent: &Value,
) -> Result<ActiveModel, Failure> {
    const WRONG: StatusCode = StatusCode::BAD_REQUEST;

    PlayerGuild::check_texts(sent)?;
    let mut row = ActiveModel {
        id: Unchanged(guild.id.clone()),
        ..Default::default()
    };
    let leader = sent
        .get("ownerId")
        .map(|id| id.as_str().unwrap_or_default())
        .filter(|leader| *leader != guild.owner_id);
    let name = async {
        match sent.get("name") {
            Some(name) => checked_name(db, member, guild, name).await.map(Some),
            None => Ok(None),
        }
    };
    let members = async {
        match leader {
            Some(leader) => {
                player::Entity::find()
                    .filter(player::Column::RpgGuildId.eq(guild.id.as_str()))
                    .filter(player::Column::UserId.eq(leader))
                    .count(db)
                    .await
            }
            None => Ok(0),
        }
    };
    let (name, members) = tokio::join!(name, members);
    if let Some(name) = name? {
        row.name = Set(name);
    }
    if let Err(refusal) = PlayerGuild::read_others(sent, &mut row) {
        return Err(refused_by_form(db, member, &refusal).await);
    }
    if let Some(leader) = leader {
        if members? == 0 {
            let why = "x5_rpgguildadm_leader_member";
            return Err(refused_by_bot(db, member, WRONG, why, &[]).await);
        }
        row.owner_id = Set(leader.to_string());
    }
    Ok(row)
}

/// `PATCH /economy/guilds/{rpg_guild_id}`: its name, description, emoji,
/// treasury or leader, who must be one of its members already.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GuildInPath { rpg_guild_id }): Path<GuildInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let before = find(db, &member, &data_id, &rpg_guild_id).await?;
    let row = read_changes(db, &member, &before, &body).await?;
    if !row.is_changed() {
        let status = StatusCode::BAD_REQUEST;
        return Err(refused_by_bot(db, &member, status, "x5_nothing_to_edit", &[]).await);
    }
    let after = row.update(db).await?;

    let mut changes = Vec::new();
    if before.name != after.name {
        changes.push(format!("nom : {} vers {}", before.name, after.name));
    }
    if before.treasury != after.treasury {
        let (old, new) = (before.treasury, after.treasury);
        changes.push(format!("trésor : {old} vers {new}"));
    }
    if before.owner_id != after.owner_id {
        changes.push(format!(
            "chef : {} vers {}",
            before.owner_id, after.owner_id
        ));
    }
    let details = if changes.is_empty() {
        after.name.clone()
    } else {
        format!("{} - {}", after.name, changes.join(", "))
    };
    record_write(
        &engine,
        &member,
        "Manuel",
        "Modification guilde RPG",
        &details,
    )
    .await;
    Ok(answer_of("guild", whole_row(&after)))
}

/// `DELETE /economy/guilds/{rpg_guild_id}/members/{user_id}`. The leader
/// stays until another one is named.
pub async fn exclude(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath {
        rpg_guild_id,
        user_id,
    }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let guild = find(db, &member, &data_id, &rpg_guild_id).await?;
    if guild.owner_id == user_id {
        let (status, why) = (StatusCode::BAD_REQUEST, "x5_rpgguildadm_leader_remove");
        return Err(refused_by_bot(db, &member, status, why, &[]).await);
    }
    let excluded = player::Entity::update_many()
        .col_expr(player::Column::RpgGuildId, Expr::value(None::<String>))
        .col_expr(player::Column::UpdatedAt, Expr::value(now()))
        .filter(player::Column::GuildId.eq(data_id))
        .filter(player::Column::UserId.eq(user_id.as_str()))
        .filter(player::Column::RpgGuildId.eq(rpg_guild_id))
        .exec(db)
        .await?
        .rows_affected;
    if excluded == 0 {
        let (status, why) = (StatusCode::NOT_FOUND, "x5_rpgguildadm_not_member");
        return Err(refused_by_bot(db, &member, status, why, &[]).await);
    }

    let details = format!("{user_id} retiré de {}", guild.name);
    let action = "Exclusion membre guilde RPG";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("success", true))
}

/// `DELETE /economy/guilds/{rpg_guild_id}`: its members keep their character,
/// its treasury and its buildings are lost.
pub async fn dissolve(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GuildInPath { rpg_guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let members = player::Entity::find()
        .filter(player::Column::RpgGuildId.eq(rpg_guild_id.as_str()))
        .count(db);
    let (guild, members) = tokio::join!(find(db, &member, &data_id, &rpg_guild_id), members);
    let (guild, members) = (guild?, members?);
    Entity::delete_by_id(rpg_guild_id.as_str()).exec(db).await?;

    let details = format!(
        "{} - {members} membre(s) détaché(s), trésor de {} perdu",
        guild.name, guild.treasury
    );
    record_write(
        &engine,
        &member,
        "Manuel",
        "Dissolution guilde RPG",
        &details,
    )
    .await;
    Ok(answer_of("success", true))
}
