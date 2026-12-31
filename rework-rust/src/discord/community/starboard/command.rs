//! `/starlight`: the authors the most often on the starboard, and what a member did there.

use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};

use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        account_picture::AccountPicture,
        panels::{DARK, PRIMARY, Panel},
    },
    sending::calls::CommandCall,
};
use guild_starboard::showing::standings;

pub async fn starlight(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    match call.path().as_slice() {
        ["top"] => top(call, guild_id).await,
        ["profile"] => profile(call, guild_id).await,
        _ => Ok(()),
    }
}

async fn top(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later().await?;
    let lang = call.lang;
    let (period, days) = match call.text("periode") {
        Some("week") => ("starlight_period_week", Some(7)),
        Some("all") => ("starlight_period_all", None),
        _ => ("starlight_period_month", Some(30)),
    };
    let authors = standings::top_authors(&call.engine.db, guild_id, days).await?;
    let title = said(lang, "starlight_top_title");
    let ranked = authors.iter().zip(1..);
    let lines = ranked.map(|((author_id, messages, best), rank): (_, u32)| {
        let values = [
            ("rank", rank.to_string()),
            ("user", format!("<@{author_id}>")),
            ("count", messages.to_string()),
            ("best", best.to_string()),
        ];
        let values = values.each_ref().map(|(key, value)| (*key, value.as_str()));
        said_with(lang, "starlight_top_line", &values)
    });
    let panel = Panel {
        color: if authors.is_empty() { DARK } else { PRIMARY },
        title: format!("{title} · {}", said(lang, period)),
        picture: None,
        parts: body(lines.collect(), said(lang, "starlight_top_empty")),
        footer: said(lang, "starlight_footer"),
    };
    let emojis = Emojis::of_discord().await;
    call.edit_answer(&panel.drawn(&emojis)).await
}

async fn profile(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let lang = call.lang;
    let target = call.member("membre");
    let user = target.map_or(&call.user, |target| target.user);
    let user_id = user.id.to_string();
    let summary = standings::of_member(&call.engine.db, guild_id, &user_id).await?;

    let mut lines = Vec::new();
    if summary.messages > 0 {
        let count = summary.messages.to_string();
        let count = [("count", count.as_str())];
        lines.push(said_with(lang, "starlight_profile_count", &count));
        let score = summary.best_score.to_string();
        let score = [("score", score.as_str())];
        lines.push(said_with(lang, "starlight_profile_best", &score));
    }
    if let Some((shown_at, address)) = &summary.last {
        let date = format!("<t:{}:R>", shown_at.and_utc().timestamp());
        let last = [("date", date.as_str()), ("url", address.as_str())];
        lines.push(said_with(lang, "starlight_profile_last", &last));
    }
    let name = user.global_name.as_deref().unwrap_or(&user.name);
    let mention = format!("<@{user_id}>");
    let otherwise = said_with(lang, "starlight_profile_empty", &[("user", &mention)]);
    let panel = Panel {
        color: PRIMARY,
        title: said_with(lang, "starlight_profile_title", &[("user", name)]),
        picture: Some(user.picture()),
        parts: body(lines, otherwise),
        footer: said(lang, "starlight_footer"),
    };
    let emojis = Emojis::of_discord().await;
    call.answer(&panel.drawn(&emojis)).await
}

/// The lines under a separator, or what is said when there is none.
fn body(lines: Vec<String>, otherwise: String) -> Vec<Component> {
    if lines.is_empty() {
        return vec![Component::text(otherwise)];
    }
    vec![
        Component::separator(true),
        Component::text(lines.join("\n")),
    ]
}
