//! `POST /migration/inspect` `{export}`: the channels and the roles of the server the
//! export of another bot names. `POST /migration/assign` `{assignments: [{setting,
//! value}]}`: the settings they fill.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{check_admin, discord_server_not_found, refused, server_for};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use forms_bot_migration::{FoundId, SETTINGS, fill_settings};
use guild_core::{access::InGuild, journal};

/// An export made to be endless is read no further.
const DEEPEST: usize = 8;
const MOST_FOUND: usize = 200;
/// Where a value that is the whole export is.
const ROOT: &str = "(racine)";

pub async fn inspect(member: InGuild, JsonBody(sent): JsonBody) -> Result<Response, Failure> {
    check_admin(&member)?;
    let Some(export) = sent.get("export") else {
        let why = "api.migration_export_empty";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    };
    let found = ids_in(export);
    let inspected = found.len();
    let candidates = of_server(&member, found).await?;
    let settings: Vec<&str> = SETTINGS.iter().map(|(setting, ..)| *setting).collect();
    let answer = json!({
        "candidates": candidates,
        "settings": settings,
        "inspected": inspected,
    });
    Ok(Json(answer).into_response())
}

/// The channels and the roles of the server `export` names, for the page.
pub async fn candidates_in(member: &InGuild, export: &Value) -> Result<Vec<FoundId>, Failure> {
    of_server(member, ids_in(export)).await
}

/// An identifier in an export, and where: `welcome.channel.0`.
type Named = (String, String);

/// No format of another bot is guessed: they all differ, and change. Everything that
/// looks like an identifier is shown with its place, and the staff says what it is.
fn ids_in(export: &Value) -> Vec<Named> {
    let mut found = Vec::new();
    collect(export, &mut Vec::new(), &mut found);
    found
}

fn collect(value: &Value, path: &mut Vec<String>, found: &mut Vec<Named>) {
    if path.len() > DEEPEST || found.len() >= MOST_FOUND {
        return;
    }
    match value {
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                path.push(at.to_string());
                collect(item, path, found);
                path.pop();
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                path.push(name.clone());
                collect(field, path, found);
                path.pop();
            }
        }
        Value::String(id) if is_discord_id(id) => {
            let place = if path.is_empty() {
                ROOT.to_string()
            } else {
                path.join(".")
            };
            found.push((place, id.clone()));
        }
        _ => {}
    }
}

/// An identifier of nothing here comes from another server.
async fn of_server(member: &InGuild, found: Vec<Named>) -> Result<Vec<FoundId>, Failure> {
    let kept = server_for(member).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let known = found.into_iter().filter_map(|(path, value)| {
        let channel = server.channel(&value).map(|one| ("channel", &one.name));
        let role = || {
            let mut roles = server.roles.iter();
            let role = roles.find(|role| role.id == value)?;
            Some(("role", &role.name))
        };
        let (kind, name) = channel.or_else(role)?;
        let name = name.clone();
        Some(FoundId {
            path,
            value,
            kind,
            name,
        })
    });
    Ok(known.collect())
}

pub async fn assign(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    if server_for(&member).await?.is_none() {
        return Err(discord_server_not_found());
    }
    let mut picked: Vec<(&'static str, _, String)> = Vec::new();
    for sent in sent["assignments"].as_array().into_iter().flatten() {
        let (setting, id) = (sent["setting"].as_str(), sent["value"].as_str());
        let known = SETTINGS.iter().find(|(name, ..)| setting == Some(*name));
        let (Some(&(_, name, column, _)), Some(id)) = (known, id) else {
            continue;
        };
        if !is_discord_id(id) {
            continue;
        }
        // Of two identifiers for one setting, the last.
        match picked.iter_mut().find(|(known, ..)| *known == name) {
            Some((.., kept)) => *kept = id.to_string(),
            None => picked.push((name, column, id.to_string())),
        }
    }
    if picked.is_empty() {
        let why = "api.migration_no_assignment";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let filled = fill_settings(&engine.db, &member.guild_id, picked).await?;
    record_filled(&engine, &member, &filled).await;
    Ok(Json(json!({ "success": true, "applied": filled })).into_response())
}

/// What follows the settings filled from an export: the bot reads them again, and the
/// journal keeps their names.
pub async fn record_filled(engine: &AEngine, member: &InGuild, filled: &[&str]) {
    forget_server_at_once(engine, &member.guild_id).await;
    let action = format!("Reprise depuis un export : {} réglage(s)", filled.len());
    let details = filled.join(", ");
    let entry = journal::Entry {
        module: "Reprise",
        action: &action,
        details: &details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
}
