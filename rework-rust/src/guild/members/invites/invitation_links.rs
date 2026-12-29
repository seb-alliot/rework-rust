//! What the dashboard changes of an invite link: where it was shared and whether it still
//! counts, which Discord isn't told of, and its removal.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{db::now, whole_row::whole_row};
use base_discord::server_content::invitations;
use base_web::{request::JsonBody, response::Failure};
use entities_measures::guild_invite::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};

/// The section that opens the page: it has no module of its own.
const MEMBERS: &str = "members";

/// The longest name of a source.
const LONGEST_SOURCE: usize = 60;

/// Whether `code` is one Discord gives: anything else would lead elsewhere.
pub fn is_code(code: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-';
    (2..=20).contains(&code.len()) && code.bytes().all(is_part)
}

pub(super) fn refuse_wrong_code(code: &str) -> Result<(), Failure> {
    if is_code(code) {
        return Ok(());
    }
    Err(wrong("api.invitation_code_invalid"))
}

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

pub(super) fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.invitation_not_found"))
}

/// The link `code` of the server, refused when it is another one's.
pub(super) async fn link_of(db: &ADb, guild_id: &str, code: &str) -> Result<Model, Failure> {
    search!(Entity => GuildId eq guild_id, Code eq code)
        .first(db)
        .await?
        .ok_or_else(not_found)
}

/// `PUT /invitations/{code}/source`: `{ sourceLabel }`, null to take it out.
pub async fn send_source(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, code)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let source = match sent.get("sourceLabel") {
        Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.trim()).filter(|name| !name.is_empty()),
        _ => return Err(wrong("api.invitation_source_invalid")),
    };
    if source.is_some_and(|name| name.encode_utf16().count() > LONGEST_SOURCE) {
        return Err(wrong("api.invitation_source_too_long"));
    }
    let source = source.map(str::to_string);
    let link = name_source(&engine, &member, &code, source).await?;
    Ok(answer(&link))
}

/// `PUT /invitations/{code}/suspend`: `{ suspended }`.
pub async fn send_suspension(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, code)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_suspended = sent["suspended"].as_bool().unwrap_or_default();
    let link = suspend(&engine, &member, &code, is_suspended).await?;
    Ok(answer(&link))
}

/// `DELETE /invitations/{code}`
pub async fn send_removal(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, code)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let link = remove(&engine, &member, &code).await?;
    Ok(answer(&link))
}

fn answer(link: &Model) -> Response {
    Json(json!({ "ok": true, "invite": whole_row(link) })).into_response()
}

/// Refuses whoever may not change the links.
pub(super) async fn check_changes(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let sections = Sections::of_any_module(db, member).await?;
    if sections.rights(MEMBERS).can_configure {
        return Ok(());
    }
    Err(sections::admins_only())
}

/// Names where the link was shared; `None` takes the name out.
pub async fn name_source(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    source: Option<String>,
) -> Result<Model, Failure> {
    check_changes(&engine.db, member).await?;
    let details = match &source {
        Some(name) => {
            format!("L'invitation {code} est maintenant attribuée à la provenance « {name} ».")
        }
        None => format!("La provenance de l'invitation {code} a été retirée."),
    };
    let changed = ActiveModel {
        source_label: Set(source),
        ..Default::default()
    };
    let entry = journal::Entry {
        module: "Invitations",
        action: "Provenance invitation",
        details: &details,
        kind: "Settings",
        channel_id: None,
    };
    change(engine, member, code, changed, entry).await
}

/// Suspends the link, or restores it.
pub async fn suspend(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    is_suspended: bool,
) -> Result<Model, Failure> {
    check_changes(&engine.db, member).await?;
    let (action, state) = if is_suspended {
        ("Suspension invitation", "suspendue")
    } else {
        ("Restauration invitation", "restaurée")
    };
    let details = format!("L'invitation {code} a été {state}.");
    let changed = ActiveModel {
        is_suspended: Set(is_suspended),
        ..Default::default()
    };
    let entry = journal::Entry {
        module: "Invitations",
        action,
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    change(engine, member, code, changed, entry).await
}

/// Marks the link as removed, then removes it from Discord.
pub async fn remove(engine: &AEngine, member: &InGuild, code: &str) -> Result<Model, Failure> {
    if !member.access.can_manage_settings() {
        let sections = Sections::of_any_module(&engine.db, member).await?;
        if !sections.rights(MEMBERS).can_delete {
            return Err(sections::admins_only());
        }
    }
    let details = format!("L'invitation {code} a été marquée comme supprimée.");
    let changed = ActiveModel {
        is_deleted: Set(true),
        ..Default::default()
    };
    let entry = journal::Entry {
        module: "Invitations",
        action: "Suppression invitation",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    let link = change(engine, member, code, changed, entry).await?;
    // The link is the server's: its row says so.
    if let Err(error) = invitations::remove(code, "Supprimée via le dashboard Kotbo").await {
        tracing::warn!(%error, code, "invitation non supprimée de Discord");
    }
    Ok(link)
}

async fn change(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    mut changed: ActiveModel,
    entry: journal::Entry<'_>,
) -> Result<Model, Failure> {
    let db = &engine.db;
    refuse_wrong_code(code)?;
    changed.updated_at = Set(now());
    let written = Entity::update_many()
        .set(changed)
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::Code.eq(code))
        .exec_with_returning(db)
        .await?;
    let link = written.into_iter().next().ok_or_else(not_found)?;
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(link)
}
