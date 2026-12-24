//! The files a channel or a category accepts or
//! refuses, when they aren't those of the whole server.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{Doing, enter};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::create_or_change, response::Failure, whole_row::whole_row},
    discord::server::{self, kind},
    entities::file_filter_rule::{ActiveModel, Column, Entity},
    formulaires::shared::once_each,
    guild::{
        access::{InGuild, Own},
        network::data_server,
    },
};

const MOST_RULES: usize = 20;
const MOST_EXTENSIONS: usize = 50;
const LONGEST_EXTENSION: usize = 10;

/// The extensions a rule names together, as the bot knows them.
pub const GROUPS: [(&str, &[&str]); 6] = [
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

/// The extensions of a text that separates them with commas or spaces: in lower
/// case, without their dot, each once.
pub fn extensions_in(sent: &str) -> Vec<String> {
    let written = sent.split(|letter: char| letter == ',' || letter.is_whitespace());
    let extensions = written.filter_map(|extension| {
        let extension = extension.trim().to_lowercase();
        let extension = extension.strip_prefix('.').unwrap_or(&extension);
        let is_one = (1..=LONGEST_EXTENSION).contains(&extension.len())
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
        is_one.then(|| extension.to_string())
    });
    let mut extensions = once_each(extensions);
    extensions.truncate(MOST_EXTENSIONS);
    extensions
}

/// The rule of a channel or a category, as `formulaires::security::FileRule`
/// gives it.
pub struct NewRule {
    pub target_id: String,
    pub is_whitelist: bool,
    pub groups: Vec<String>,
    pub extensions: Vec<String>,
}

/// Refuses a member who may not give a rule.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// What the page of the filters shows of them.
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

/// Gives a channel or a category its rule, or changes the one it has. After
/// `check_write`.
pub async fn write(engine: &AEngine, member: &InGuild, rule: NewRule) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let target = if rule.target_id.is_empty() {
        None
    } else {
        is_category(guild_id, &rule.target_id).await?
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
    if ruled.len() >= MOST_RULES && !ruled.contains(&rule.target_id) {
        let why = tf("api.file_rule_too_many", &[&MOST_RULES.to_string()]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let row = ActiveModel {
        guild_id: Set(data_id),
        target_id: Set(rule.target_id),
        target_type: Set(if is_category { "CATEGORY" } else { "CHANNEL" }.to_string()),
        mode: Set(if rule.is_whitelist {
            "WHITELIST"
        } else {
            "BLACKLIST"
        }
        .to_string()),
        groups: Set(Some(rule.groups)),
        extensions: Set(Some(rule.extensions)),
        ..Default::default()
    };
    create_or_change(db, row, &[Column::GuildId, Column::TargetId]).await?;

    // The bot keeps the rules for a minute.
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// Takes out the rule `rule_id`: one already gone isn't an error.
pub async fn remove(engine: &AEngine, member: &InGuild, rule_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    Entity::delete_many()
        .filter(Column::Id.eq(rule_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;

    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}
