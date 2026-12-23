//! `PATCH` and `DELETE /economy/guilds/{rpg_guild_id}`, and its `/members`:
//! what the staff corrects in a guild its players founded. In the game only
//! its leader may touch it, who may be gone.
use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{enter, refused, refused_by_bot, written};
use crate::{
    common::{
        db::now,
        request::JsonBody,
        response::Failure,
        sent_values::{length, number, text},
        whole_row::whole_row,
    },
    entities::{
        rpg_guild::{ActiveModel, Column, Entity, Model},
        rpg_profile as player,
    },
    guild::{access::InGuild, network::data_server},
};

const SHORTEST_NAME: usize = 3;
const LONGEST_NAME: usize = 32;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_EMOJI: usize = 16;
const RICHEST: i32 = 100_000_000;

/// A server's own emoji, or a single pictogram with what completes it: a skin
/// tone, or others joined to it.
static ONE_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:<a?:[0-9A-Za-z_]{2,32}:[0-9]{17,20}>|\p{Extended_Pictographic}[\p{Grapheme_Extend}\p{Emoji_Modifier}]*(?:\x{200D}\p{Extended_Pictographic}[\p{Grapheme_Extend}\p{Emoji_Modifier}]*)*)$",
    )
    .expect("the pattern is valid")
});

#[derive(Deserialize)]
pub struct GuildInPath {
    rpg_guild_id: String,
}

#[derive(Deserialize)]
pub struct MemberInPath {
    rpg_guild_id: String,
    user_id: String,
}

async fn find(db: &ADb, member: &InGuild, data_id: &str, id: &str) -> Result<Model, Failure> {
    let guild = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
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
    guild: &Model,
    sent: &Value,
) -> Result<String, Failure> {
    const WRONG: StatusCode = StatusCode::BAD_REQUEST;

    let name = text(Some(sent));
    if !(SHORTEST_NAME..=LONGEST_NAME).contains(&length(name)) {
        let limits = [SHORTEST_NAME.to_string(), LONGEST_NAME.to_string()];
        let values = [("min", limits[0].as_str()), ("max", limits[1].as_str())];
        let why = "rpg_err_guild_name_length";
        return Err(refused_by_bot(db, member, WRONG, why, &values).await);
    }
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
    guild: &Model,
    sent: &Value,
) -> Result<ActiveModel, Failure> {
    const WRONG: StatusCode = StatusCode::BAD_REQUEST;

    // Read as empty, a `null` would erase the description.
    let texts = ["name", "description", "emoji"];
    if texts
        .iter()
        .any(|field| sent.get(*field).is_some_and(|value| !value.is_string()))
    {
        return Err(refused(WRONG, "api.game_guild_text_expected"));
    }

    let mut row = ActiveModel {
        id: Unchanged(guild.id.clone()),
        ..Default::default()
    };
    if let Some(name) = sent.get("name") {
        row.name = Set(checked_name(db, member, guild, name).await?);
    }
    if let Some(description) = sent.get("description") {
        let description = text(Some(description));
        if length(description) > LONGEST_DESCRIPTION {
            let most = LONGEST_DESCRIPTION.to_string();
            let values = [("max", most.as_str())];
            let why = "rpg_err_guild_description_length";
            return Err(refused_by_bot(db, member, WRONG, why, &values).await);
        }
        row.description = Set((!description.is_empty()).then(|| description.to_string()));
    }
    let emoji = text(sent.get("emoji"));
    if !emoji.is_empty() {
        let is_one =
            ONE_EMOJI.is_match(emoji) && (emoji.starts_with('<') || length(emoji) <= LONGEST_EMOJI);
        if !is_one {
            let why = "rpg_err_guild_emoji";
            return Err(refused_by_bot(db, member, WRONG, why, &[]).await);
        }
        row.emoji = Set(emoji.to_string());
    }
    if let Some(treasury) = sent.get("treasury") {
        let treasury = number(Some(treasury))
            .filter(|coins| coins.fract() == 0.0 && (0.0..=f64::from(RICHEST)).contains(coins));
        let Some(treasury) = treasury else {
            let most = RICHEST.to_string();
            let values = [("min", "0"), ("max", most.as_str())];
            let why = "x5_rpgguildadm_treasury_range";
            return Err(refused_by_bot(db, member, WRONG, why, &values).await);
        };
        row.treasury = Set(treasury as i32);
    }
    let leader = sent
        .get("ownerId")
        .map(|id| id.as_str().unwrap_or_default());
    if let Some(leader) = leader.filter(|leader| *leader != guild.owner_id) {
        let is_member = player::Entity::find()
            .filter(player::Column::RpgGuildId.eq(guild.id.as_str()))
            .filter(player::Column::UserId.eq(leader))
            .count(db)
            .await?
            > 0;
        if !is_member {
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
    written(
        &engine,
        &member,
        "Manuel",
        "Modification guilde RPG",
        &details,
    )
    .await;
    Ok(Json(json!({ "guild": whole_row(&after) })).into_response())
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
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true })).into_response())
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
    let guild = find(db, &member, &data_id, &rpg_guild_id).await?;
    let members = player::Entity::find()
        .filter(player::Column::RpgGuildId.eq(rpg_guild_id.as_str()))
        .count(db)
        .await?;
    Entity::delete_by_id(rpg_guild_id.as_str()).exec(db).await?;

    let details = format!(
        "{} - {members} membre(s) détaché(s), trésor de {} perdu",
        guild.name, guild.treasury
    );
    written(
        &engine,
        &member,
        "Manuel",
        "Dissolution guilde RPG",
        &details,
    )
    .await;
    Ok(Json(json!({ "success": true })).into_response())
}
