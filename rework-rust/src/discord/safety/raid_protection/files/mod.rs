//! The files a server refuses, for their extension or because they aren't what they say.
// Bot: fileExtensionFilter.ts, `handleFileExtensionMessage`.
mod disguise;
mod rule;

use runique::translation::Lang;
use twilight_model::channel::Attachment;

use self::rule::{Mode, Rule};
use crate::other_servers::is_free;
use base_discord::requests::messages::Message;
use discord_automod::{
    auto_sanction::{self, DELETE},
    message_filters::posted::Posted,
};
use discord_shared::checks::failures::Failed;
use entities_protection::raid_protection_config::Model as Settings;
use guild_discord_logs::event_channel::publish;
use guild_moderation::{applied_sanctions::by_filter::label, bot_texts::said};

/// The event of the journals.
const EVENT: &str = "automod_files";

/// Removes a message with a refused file and sanctions its author; `false` when it stays,
/// and the next filters judge it.
pub async fn refuse(posted: &Posted<'_>, settings: &Settings) -> Result<bool, Failed> {
    let forwarded = posted.message.message_snapshots.iter();
    let forwarded = forwarded.flat_map(|forwarded| &forwarded.message.attachments);
    let files: Vec<&Attachment> = posted.message.attachments.iter().chain(forwarded).collect();
    if files.is_empty() || is_free(posted.server, posted.author) {
        return Ok(false);
    }
    let (engine, guild_id) = (posted.engine, posted.guild_id);
    let rule = rule::of_channel(&engine.db, posted, settings).await?;
    let always_checked = settings.file_reject_corrupted;
    if rule.is_none() && !always_checked {
        return Ok(false);
    }
    let lang = posted.lang().await;
    let refused = first_refused(&files, rule.as_ref(), always_checked, lang).await;
    let Some((file, why)) = refused else {
        return Ok(false);
    };
    posted.remove().await;

    let name = file.filename.as_str();
    let reason = said(lang, "x7_fileext_sanction_reason", &[("file", name)]);
    let duration_min = settings.file_duration_min;
    let chosen = (auto_sanction::known(&settings.file_sanction), duration_min);
    let given = auto_sanction::apply(engine, guild_id, posted.author, chosen, &reason).await;

    let values = [("user", posted.author.id()), ("channel", posted.channel_id)];
    let title = said(lang, "x7_fileext_log_title", &values);
    let outcome = if given.is_done && given.action != DELETE {
        let sanction = label(given.action, duration_min);
        said(lang, "x7_fileext_log_sanction", &[("sanction", &sanction)])
    } else {
        said(lang, "x7_fileext_log_deleted_only", &[])
    };
    let told = Message::text(format!("{title}\n`{name}` : {why}\n{outcome}"));
    publish(&engine.db, guild_id, EVENT, None, told).await;
    Ok(true)
}

/// The first file refused, and why.
async fn first_refused<'a>(
    files: &[&'a Attachment],
    rule: Option<&Rule>,
    always_checked: bool,
    lang: Lang,
) -> Option<(&'a Attachment, String)> {
    let is_checked = always_checked || rule.is_some_and(Rule::looks_for_disguises);
    for &file in files {
        let extension = extension_of(&file.filename);
        if let Some(rule) = rule
            && rule.refuses(&extension)
        {
            return Some((file, told(rule, &extension, lang)));
        }
        if is_checked && let Some(disguise) = disguise::of(file, &extension, lang).await {
            let why = said(lang, "x7_fileext_corrupted", &[("disguise", &disguise)]);
            return Some((file, why));
        }
    }
    None
}

/// Why the rule refuses the extension.
fn told(rule: &Rule, extension: &str, lang: Lang) -> String {
    let scope = said(lang, rule.scope, &[]);
    if rule.mode == Mode::AllBut {
        let shown = if extension.is_empty() {
            said(lang, "x7_fileext_absent", &[])
        } else {
            format!(".{extension}")
        };
        let values = [("ext", shown.as_str()), ("scope", scope.as_str())];
        return said(lang, "x7_fileext_ext_not_allowed", &values);
    }
    let values = [("ext", extension), ("scope", scope.as_str())];
    said(lang, "x7_fileext_ext_refused", &values)
}

/// In lower case, without its dot; empty for a name without one.
fn extension_of(name: &str) -> String {
    let extension = name.trim().rsplit_once('.').map(|(_, extension)| extension);
    let is_one = |extension: &&str| {
        (1..=10).contains(&extension.len())
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
    };
    let extension = extension.filter(is_one).unwrap_or_default();
    extension.to_ascii_lowercase()
}
