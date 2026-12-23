//! `/raid-protection/file-rules`: the files a channel or a category accepts or
//! refuses, when they aren't those of the whole server.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Doing, enter};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::create_or_change, format::strings_in, request::JsonBody, response::Failure,
        whole_row::whole_row,
    },
    discord::server::{self, kind},
    entities::file_filter_rule::{ActiveModel, Column, Entity},
    guild::{access::Own, network::data_server},
};

const MOST_RULES: usize = 20;
const MOST_EXTENSIONS: usize = 50;
const LONGEST_EXTENSION: usize = 10;

/// The extensions a rule names together, as the bot knows them.
const GROUPS: [(&str, &[&str]); 6] = [
    (
        "EXECUTABLES",
        &[
            "exe", "msi", "msp", "bat", "cmd", "com", "scr", "pif", "cpl", "ps1", "psm1", "vbs",
            "vbe", "js", "jse", "wsf", "wsh", "hta", "jar", "apk", "xapk", "ipa", "app", "dmg",
            "pkg", "deb", "rpm", "sh", "run", "bin", "elf", "lnk", "reg", "gadget", "appx", "msix",
            "dll", "sys",
        ],
    ),
    (
        "IMAGES",
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg", "heic", "heif",
            "avif", "ico",
        ],
    ),
    (
        "VIDEOS",
        &[
            "mp4", "mov", "webm", "mkv", "avi", "wmv", "flv", "m4v", "3gp", "mpeg", "mpg",
        ],
    ),
    (
        "AUDIO",
        &[
            "mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "wma", "mid", "midi",
        ],
    ),
    (
        "ARCHIVES",
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "iso", "img", "cab", "lz",
            "lzma",
        ],
    ),
    (
        "DOCUMENTS",
        &[
            "pdf", "doc", "docx", "docm", "xls", "xlsx", "xlsm", "ppt", "pptx", "pptm", "odt",
            "ods", "odp", "rtf", "txt", "csv", "md", "epub", "html", "htm", "xml", "json",
        ],
    ),
];

#[derive(Deserialize)]
pub struct RuleInPath {
    rule_id: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let rules = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;

    let rules: Vec<Value> = rules.iter().map(whole_row).collect();
    let groups: Map<String, Value> = GROUPS
        .iter()
        .map(|(name, extensions)| (ToString::to_string(name), json!(extensions)))
        .collect();
    let answer = json!({ "rules": rules, "groups": groups, "maxRules": MOST_RULES });
    Ok(Json(answer).into_response())
}

/// The extensions of a list, or of a text that separates them with commas or
/// spaces: in lower case, without their dot, each once.
fn extensions(sent: Option<&Value>) -> Vec<String> {
    let written: Vec<String> = match sent {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|extension| match extension {
                Value::String(extension) => Some(extension.clone()),
                // `7` alone is an extension like another.
                Value::Number(extension) => Some(extension.to_string()),
                _ => None,
            })
            .collect(),
        Some(Value::String(text)) => text
            .split(|letter: char| letter == ',' || letter.is_whitespace())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    let mut kept: Vec<String> = Vec::new();
    for extension in written {
        let extension = extension.trim().to_lowercase();
        let extension = extension.strip_prefix('.').unwrap_or(&extension);
        let is_one = (1..=LONGEST_EXTENSION).contains(&extension.len())
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if is_one && !kept.iter().any(|known| known == extension) {
            kept.push(extension.to_string());
        }
    }
    kept.truncate(MOST_EXTENSIONS);
    kept
}

/// Whether the server has the channel `id`, and whether it is a category. One
/// created since the server was last read is asked for again.
async fn is_category(guild_id: &str, id: &str) -> Result<Option<bool>, Failure> {
    let known = server::server(guild_id).await?;
    if let Some(channel) = (*known).as_ref().and_then(|server| server.channel(id)) {
        return Ok(Some(channel.kind == kind::CATEGORY));
    }
    let server = server::ask_server(guild_id).await?;
    let channel = server.as_ref().and_then(|server| server.channel(id));
    Ok(channel.map(|channel| channel.kind == kind::CATEGORY))
}

/// `POST /raid-protection/file-rules`: gives a channel or a category its rule,
/// or changes the one it has.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let target_id = body.get("targetId").and_then(Value::as_str).unwrap_or("");
    let target = if target_id.is_empty() {
        None
    } else {
        is_category(guild_id, target_id).await?
    };
    let Some(is_category) = target else {
        let why = t("api.file_rule_channel_not_found");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let ruled: Vec<String> = Entity::find()
        .select_only()
        .column(Column::TargetId)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple()
        .all(db)
        .await?;
    if ruled.len() >= MOST_RULES && !ruled.iter().any(|ruled| ruled == target_id) {
        let why = tf("api.file_rule_too_many", &[&MOST_RULES.to_string()]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let is_whitelist = body.get("mode").and_then(Value::as_str) == Some("WHITELIST");
    let groups: Vec<String> = body
        .get("groups")
        .into_iter()
        .flat_map(strings_in)
        .filter(|sent| GROUPS.iter().any(|(name, _)| name == sent))
        .map(str::to_string)
        .collect();
    let row = ActiveModel {
        guild_id: Set(data_id),
        target_id: Set(target_id.to_string()),
        target_type: Set(if is_category { "CATEGORY" } else { "CHANNEL" }.to_string()),
        mode: Set(if is_whitelist {
            "WHITELIST"
        } else {
            "BLACKLIST"
        }
        .to_string()),
        groups: Set(Some(groups)),
        extensions: Set(Some(extensions(body.get("extensions")))),
        ..Default::default()
    };
    let rule = create_or_change(db, row, &[Column::GuildId, Column::TargetId]).await?;

    // The bot keeps the rules for a minute.
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(json!({ "rule": whole_row(&rule) })).into_response())
}

/// `DELETE /raid-protection/file-rules/{rule_id}`: a rule already gone isn't
/// an error.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { rule_id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    Entity::delete_many()
        .filter(Column::Id.eq(rule_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}
