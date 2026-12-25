//! `PATCH /api/dashboard/guilds/{guild_id}/members/{user_id}/note`: what the
//! moderators keep in writing about a member.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{create_or_change, now},
        web::{request::JsonBody, response::Failure, sent_values::date_in},
        writing::format::is_discord_id,
    },
    discord::{
        people::identities::avatar_of,
        server_content::server::{Member, ask_member},
    },
};
use entities_servers::member_profile::{ActiveModel, Column, Entity};
use guild_core::{access::Own, features::sections::Sections, journal, network::data_server};

/// The section of the members, which has no module of its own.
const MEMBERS: &str = "members";
/// The size the bot keeps the pictures in.
const PICTURE: u16 = 256;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Discord writes in an identifier when it was given.
fn created_at(user_id: &str) -> Option<NaiveDateTime> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let id: u64 = user_id.parse().ok()?;
    let milliseconds = i64::try_from(id >> 22).ok()? + DISCORD_STARTED_MS;
    DateTime::from_timestamp_millis(milliseconds).map(|date| date.naive_utc())
}

/// The profile of someone the database doesn't know yet, as Discord shows them.
fn profile_of(guild_id: &str, member: &Member) -> ActiveModel {
    let user = &member.user;
    ActiveModel {
        user_tag: Set(Some(user.tag())),
        username: Set(Some(user.username.clone())),
        global_name: Set(user.global_name.clone()),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(avatar_of(guild_id, member, PICTURE)),
        is_bot: Set(user.bot),
        account_created_at: Set(created_at(&user.id)),
        guild_joined_at: Set(member.joined_at.as_deref().and_then(date_in)),
        ..Default::default()
    }
}

/// `PATCH /members/{user_id}/note`: `{ note }`, none to erase it.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of_any_module(db, &member).await?;
    if !member.access.can_manage_settings() && !sections.rights(MEMBERS).can_moderate {
        let why = t("api.member_moderation_denied");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    // A mention copied from Discord may keep its `!`.
    let user_id = user_id.strip_prefix('!').unwrap_or(&user_id);
    let invalid = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    if !is_discord_id(user_id) {
        return Err(invalid("api.member_id_invalid"));
    }
    let note = match sent.get("note") {
        None | Some(Value::Null) => None,
        Some(Value::String(note)) => Some(note.clone()),
        Some(_) => return Err(invalid("api.payload_invalid")),
    };

    let data_id = data_server(db, &member.guild_id).await;
    let changed = Entity::update_many()
        .set(ActiveModel {
            moderator_note: Set(note.clone()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    if changed.rows_affected == 0 {
        // Discord not answering leaves a profile without a name: the bot fills
        // it when it next sees the member.
        let known = ask_member(&member.guild_id, user_id).await.ok().flatten();
        let mut profile = known
            .as_ref()
            .map(|known| profile_of(&member.guild_id, known))
            .unwrap_or_default();
        profile.guild_id = Set(data_id);
        profile.user_id = Set(user_id.to_string());
        profile.moderator_note = Set(note.clone());
        create_or_change(db, profile, &[Column::GuildId, Column::UserId]).await?;
    }

    let details = format!("Note mise à jour pour l'utilisateur {user_id}.");
    let entry = journal::Entry {
        module: "Members",
        action: "Mise à jour note modérateur",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true, "note": note })).into_response())
}
