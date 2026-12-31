//! `/dc`: the accounts of one member, linked by the staff or on the word of the member.
// Bot: dc.ts.
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{
        failures::Failed,
        moderators::{helps_moderate, is_admin, may_silence},
    },
    language::{said, said_counted, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};
use guild_members::double_accounts::young_accounts::{USUAL_DAYS, scan_server};

use crate::{by_staff, requests};

/// How many members an answer names.
const MOST_NAMED: usize = 10;

/// The accounts `account1` and `account2`.
pub struct Both<'a> {
    pub first: &'a str,
    pub second: &'a str,
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call, "dc_guild_only").await;
    };
    let id_of = |name: &str| call.member(name).map(|chosen| chosen.user.id.to_string());
    let path = call.path();
    let asked = path.first().copied().unwrap_or_default();
    if matches!(asked, "list" | "main" | "unlink") && !may_silence(call) {
        return refuse(call, "dc_no_mod_perm").await;
    }
    match asked {
        "scan" | "rescan" => scan(call, guild_id).await,
        "list" => match id_of("target") {
            Some(target) => by_staff::list(call, guild_id, &target).await,
            None => Ok(()),
        },
        "main" => match id_of("account") {
            Some(account) => by_staff::choose_main(call, guild_id, &account).await,
            None => Ok(()),
        },
        "report" => match id_of("main") {
            Some(main) => requests::report(call, guild_id, &main).await,
            None => Ok(()),
        },
        _ => {
            let (Some(first), Some(second)) = (id_of("account1"), id_of("account2")) else {
                return Ok(());
            };
            let both = Both {
                first: &first,
                second: &second,
            };
            if asked == "unlink" {
                by_staff::unlink(call, guild_id, both).await
            } else {
                link(call, guild_id, both).await
            }
        }
    }
}

pub async fn refuse(call: &CommandCall, why: &str) -> Result<(), Failed> {
    call.answer_privately(&Message::text(said(call.lang, why)))
        .await
}

/// The staff links any accounts at once, the others ask for their own.
async fn link(call: &CommandCall, guild_id: &str, both: Both<'_>) -> Result<(), Failed> {
    if both.first == both.second {
        return refuse(call, "dc_link_self").await;
    }
    let reason = call.text("reason");
    if helps_moderate(call, guild_id).await? {
        return if reason.is_none() && !is_admin(call) {
            refuse(call, "dc_staff_reason_required").await
        } else {
            by_staff::link(call, guild_id, both, reason).await
        };
    }
    if both.first != call.user_id && both.second != call.user_id {
        return refuse(call, "dc_link_own_only").await;
    }
    requests::link(call, guild_id, both, reason).await
}

async fn scan(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    if !helps_moderate(call, guild_id).await? {
        return refuse(call, "dc_scan_no_perm").await;
    }
    call.answer_later_privately().await?;
    let lang = call.lang;
    let days = call.integer("max_days").unwrap_or(USUAL_DAYS);
    let scanned = scan_server(&call.engine, guild_id, days).await?;
    let found = scanned.young.len();
    let mut lines = vec![
        said_counted(lang, "dc_scan_scanned", scanned.looked_at),
        said_counted(lang, "dc_scan_flagged", found),
        said_with(lang, "dc_scan_threshold", &[("days", &days.to_string())]),
    ];
    if found > 0 {
        lines.extend([String::new(), said(lang, "dc_scan_first")]);
        lines.extend(scanned.young.iter().take(MOST_NAMED).map(|young| {
            let user = format!("<@{}>", young.user_id);
            said_with(
                lang,
                "dc_scan_match",
                &[("user", &user), ("age", &young.age)],
            )
        }));
        if found > MOST_NAMED {
            lines.push(said_counted(lang, "dc_scan_more", found - MOST_NAMED));
        }
    }
    let title = said(lang, "dc_scan_title");
    let embed = embeds::info(lang, &title, lines.join("\n")).await;
    call.edit_answer(&Message::embed(embed)).await
}
