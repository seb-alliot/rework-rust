//! `PATCH /api/dashboard/guilds/{guild_id}/members/{user_id}/note`: what the
//! moderators keep in writing about a member.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use base_database::db::{create_or_change, now};
use base_discord::server_content::server::ask_member;
use base_discord_people::new_profiles::profile_of;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::length};
use entities_servers::member_profile::{ActiveModel, Column, Entity};
use guild_core::{access::Own, features::sections::Sections, journal, network::data_server};

/// The section of the members, which has no module of its own.
const MEMBERS: &str = "members";
/// What the form of `/note` takes: it doesn't open on a longer one.
pub const LONGEST_NOTE: usize = 1000;
/// A line [`automatic_line`] wrote.
static AUTOMATIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[Auto [0-9]{4}-[0-9]{2}-[0-9]{2}\] ").expect("the pattern is valid")
});

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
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

    keep(db, &member.guild_id, user_id, note.clone()).await?;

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

/// Writes `note` over the one before; `None` erases it.
pub async fn keep(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    note: Option<String>,
) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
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
        let mut profile = new_profile(guild_id, data_id, user_id).await;
        profile.moderator_note = Set(note);
        create_or_change(db, profile, &[Column::GuildId, Column::UserId]).await?;
    }
    Ok(())
}

/// Discord not answering leaves a profile without a name: the bot fills it when it next
/// sees the member.
async fn new_profile(guild_id: &str, data_id: String, user_id: &str) -> ActiveModel {
    let known = ask_member(guild_id, user_id).await.ok().flatten();
    let mut profile = known
        .as_ref()
        .map(|known| profile_of(guild_id, known))
        .unwrap_or_default();
    profile.guild_id = Set(data_id);
    profile.user_id = Set(user_id.to_string());
    profile
}

/// `text` as an automation writes it in a note, dated from today: that is what tells it
/// from what the staff wrote.
pub fn automatic_line(text: &str) -> String {
    format!("[Auto {}] {text}", Utc::now().format("%Y-%m-%d"))
}

/// Adds `line` under the note. To make room, only the oldest lines of the automations go;
/// `false`, and nothing written, when that isn't enough.
// Bot: effects.ts, `AddMemberNote`, read the note then wrote it whole again: of two lines
// added at once, one was lost.
pub async fn add_line(db: &ADb, guild_id: &str, user_id: &str, line: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let kept = || search!(Entity => GuildId eq data_id.as_str(), UserId eq user_id);
    // Before the note is held: Discord may take its time to name the member.
    if kept().count(db).await? == 0 {
        let profile = new_profile(guild_id, data_id.clone(), user_id).await;
        create_or_change(db, profile, &[Column::GuildId, Column::UserId]).await?;
    }

    let transaction = db.begin().await?;
    let note: Option<Option<String>> = kept()
        .into_select()
        .select_only()
        .column(Column::ModeratorNote)
        .lock_exclusive()
        .into_tuple()
        .one(&transaction)
        .await?;
    let Some(note) = with_line(note.flatten().as_deref(), line) else {
        return Ok(false);
    };
    Entity::update_many()
        .set(ActiveModel {
            moderator_note: Set(Some(note)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::UserId.eq(user_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(true)
}

fn with_line(note: Option<&str>, line: &str) -> Option<String> {
    let note = note.filter(|note| !note.is_empty());
    let mut lines: Vec<&str> = note.into_iter().flat_map(|note| note.split('\n')).collect();
    loop {
        let whole = [lines.as_slice(), &[line]].concat().join("\n");
        if length(&whole) <= LONGEST_NOTE {
            return Some(whole);
        }
        let oldest = lines.iter().position(|line| AUTOMATIC.is_match(line))?;
        lines.remove(oldest);
    }
}
