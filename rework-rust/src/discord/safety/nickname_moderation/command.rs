//! `/rescan`: the young accounts, the nicknames, and the messages of the past.
// Bot: rescan.ts.
use runique::{prelude::*, translation::Lang};

use base_bot::told::after_write::{PAST_MESSAGES, tell_bot_about};
use base_discord::requests::messages::{Embed, Message};
use discord_shared::{
    checks::{failures::Failed, moderators::helps_moderate},
    language::{said, said_counted, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};
use guild_members::double_accounts::young_accounts::{self, USUAL_DAYS};

use crate::scan;

/// How many members an answer names.
const MOST_NAMED: usize = 10;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let lang = call.lang;
    let refusal = match call.guild_id.as_deref() {
        None => "b4_rescan_guild_only",
        Some(guild_id) if !helps_moderate(call, guild_id).await? => "b4_rescan_no_permission",
        Some(guild_id) => {
            call.answer_later_privately().await?;
            let embed = match call.path().as_slice() {
                ["dc", _] => young(call, guild_id).await?,
                ["pseudo", _] => nicknames(call, guild_id).await?,
                _ => past_messages(call, guild_id).await,
            };
            return call.edit_answer(&Message::embed(embed)).await;
        }
    };
    call.answer_privately(&Message::text(said(lang, refusal)))
        .await
}

/// Under `header`, the first of `named`, and how many are left out.
fn add_named(lines: &mut Vec<String>, lang: Lang, header: &str, named: &[String]) {
    if named.is_empty() {
        return;
    }
    lines.extend([String::new(), said(lang, header)]);
    lines.extend(named.iter().take(MOST_NAMED).cloned());
    if named.len() > MOST_NAMED {
        lines.push(said_counted(
            lang,
            "b4_rescan_and_others",
            named.len() - MOST_NAMED,
        ));
    }
}

async fn young(call: &CommandCall, guild_id: &str) -> Result<Embed, Failed> {
    let lang = call.lang;
    let days = call.integer("seuil_jours").unwrap_or(USUAL_DAYS);
    let scanned = young_accounts::scan_server(&call.engine, guild_id, days).await?;
    let word = if days > 1 {
        "b4_rescan_days"
    } else {
        "b4_rescan_day"
    };
    let about = [("days", &*days.to_string()), ("dayWord", &said(lang, word))];
    let mut lines = vec![
        said_counted(lang, "b4_rescan_members_analyzed", scanned.looked_at),
        said_counted(lang, "b4_rescan_members_flagged", scanned.young.len()),
        said_with(lang, "b4_rescan_dc_threshold", &about),
    ];
    let named = scanned.young.iter().map(|young| {
        let about = [("userId", &*young.user_id), ("ageLabel", &young.age)];
        said_with(lang, "b4_rescan_dc_preview_line", &about)
    });
    let named: Vec<String> = named.collect();
    add_named(&mut lines, lang, "b4_rescan_dc_first_flags", &named);
    let title = said(lang, "b4_rescan_dc_done_title");
    Ok(embeds::info(lang, &title, lines.join("\n")).await)
}

async fn nicknames(call: &CommandCall, guild_id: &str) -> Result<Embed, Failed> {
    let lang = call.lang;
    let scanned = scan::scan(&call.engine.db, guild_id).await?;
    let mut lines = vec![
        said_counted(lang, "b4_rescan_members_analyzed", scanned.looked_at),
        said_counted(lang, "b4_rescan_pseudo_moderated", scanned.renamed.len()),
        said_counted(lang, "b4_rescan_pseudo_skipped", scanned.skipped),
    ];
    if scanned.errors > 0 {
        lines.push(said_counted(lang, "b4_rescan_errors_line", scanned.errors));
    }
    let named = scanned.renamed.iter();
    let named = named.map(|renamed| format!("• <@{}> - `{}`", renamed.user_id, renamed.original));
    let named: Vec<String> = named.collect();
    add_named(
        &mut lines,
        lang,
        "b4_rescan_pseudo_moderated_header",
        &named,
    );
    let title = said(lang, "b4_rescan_pseudo_done_title");
    let lines = lines.join("\n");
    Ok(if named.is_empty() {
        embeds::info(lang, &title, lines).await
    } else {
        embeds::success(lang, &title, lines).await
    })
}

/// The TypeScript bot counts them, with the profiles it reads when a server begins.
async fn past_messages(call: &CommandCall, guild_id: &str) -> Embed {
    #[derive(Serialize)]
    struct Asked {
        force: bool,
    }

    let lang = call.lang;
    let force = call.boolean("forcer").unwrap_or(false);
    tell_bot_about(guild_id, PAST_MESSAGES, Asked { force });
    let forced = if force {
        "b4_rescan_stats_forced_yes"
    } else {
        "b4_rescan_stats_forced_no"
    };
    let about = [("forced", &*said(lang, forced))];
    let title = said(lang, "b4_rescan_stats_started_title");
    let started = said_with(lang, "b4_rescan_stats_started_desc", &about);
    embeds::success(lang, &title, started).await
}
