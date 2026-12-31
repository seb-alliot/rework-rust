//! `/rep top`: the ten members with the most points.
use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{DARK, PRIMARY, Panel},
    sending::calls::CommandCall,
};
use guild_reputation::standings;

const MOST_MEMBERS: u64 = 10;

pub async fn top(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later().await?;
    let lang = call.lang;
    let period = call.text("periode");
    // Both follow the words `standings` tells apart: any other is since ever.
    let (period_name, nobody) = match period {
        Some("week") => ("b2_rep_period_week", "b2_rep_leaderboard_empty_period"),
        Some("month") => ("b2_rep_period_month", "b2_rep_leaderboard_empty_period"),
        _ => ("b2_rep_period_all", "b2_rep_leaderboard_empty"),
    };
    let board = standings::leaderboard(&call.engine.db, guild_id, period, MOST_MEMBERS).await?;

    let emojis = Emojis::of_discord().await;
    let title = format!(
        "{} {} · {}",
        emojis.draw(":trophy:"),
        said(lang, "b2_rep_leaderboard_title"),
        said(lang, period_name)
    );
    let panel = if board.leaders.is_empty() {
        let text = format!("{} {}", emojis.draw(":info:"), said(lang, nobody));
        Panel {
            color: DARK,
            title,
            picture: None,
            parts: vec![Component::text(text)],
            footer: said(lang, "b2_rep_reputation"),
        }
    } else {
        let leaders = board.leaders.iter().zip(1..);
        let lines: Vec<String> = leaders
            .map(|((user_id, points), rank)| {
                format!("{} <@{user_id}> - **{points}** rep", medal(&emojis, rank))
            })
            .collect();
        let givers = board.givers.to_string();
        Panel {
            color: PRIMARY,
            title,
            picture: None,
            parts: vec![
                Component::separator(true),
                Component::text(lines.join("\n")),
            ],
            footer: said_with(lang, "b2_rep_leaderboard_footer", &[("count", &givers)]),
        }
    };
    call.edit_answer(&panel.drawn(&emojis)).await
}

fn medal(emojis: &Emojis, rank: u32) -> String {
    match rank {
        1..=3 => emojis.draw(&format!(":rank{rank}:")),
        _ => format!("**#{rank}**"),
    }
}
