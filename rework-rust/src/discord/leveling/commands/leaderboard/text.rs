//! The ranking as a text: a bar for each member.

use super::{Asked, Kind, Ranked};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::{emojis::Emojis, server},
};
use base_writing::format::grouped_number;
use discord_shared::language::{said, said_with};
use guild_progression::levels::Curve;

const BAR_LENGTH: usize = 8;
/// What a level asks when the curve asks nothing: at the last one, say.
const USUAL_XP_ASKED: i64 = 300;

pub(super) async fn written(asked: &Asked<'_>, ranked: &[Ranked], curve: &Curve) -> Message {
    let lang = asked.call.lang;
    let emojis = Emojis::of_discord().await;
    let title = said_with(
        lang,
        "c5_leaderboard_top10_title",
        &[("type", &asked.label())],
    );
    let subtitle = if asked.kind == Kind::Xp {
        said(lang, "c5_leaderboard_subtitle_xp")
    } else {
        let days = asked.days.to_string();
        said_with(lang, "c5_leaderboard_subtitle_period", &[("days", &days)])
    };
    let server_name = match server::server(asked.guild_id).await {
        Ok(found) => (*found).as_ref().map(|server| server.name.clone()),
        Err(_) => None,
    };
    let server_name = server_name.unwrap_or_else(|| said(lang, "c5_leaderboard_guild_fallback"));

    let best = ranked.first().map_or(0, |first| first.score.score);
    let mut lines = format!("**{server_name}**\n");
    for (place, member) in ranked.iter().enumerate() {
        let place = place_drawn(&emojis, place + 1);
        let name = &member.name;
        let score = member.score.score;
        let line = if asked.kind == Kind::Xp {
            let level = member.score.level;
            let tag = said_with(
                lang,
                "c5_leaderboard_level_tag",
                &[("level", &level.to_string())],
            );
            let percent = progress(score, level, curve);
            let bar = bar(&emojis, percent);
            format!("\n{place} **[{tag}]** {name}\n{bar} `{percent}%`")
        } else {
            let bar = bar(&emojis, share(score, if best == 0 { 1 } else { best }));
            let score = if asked.kind == Kind::Voice {
                format!("{}h {}m", score / 60, score % 60)
            } else {
                grouped_number(score, "fr")
            };
            format!("\n{place} {name}\n{bar} `{score}`")
        };
        lines.push_str(&line);
    }

    let trophy = emojis.draw(":trophy:");
    let parts = vec![
        Component::text(format!("### {trophy} {title}")),
        Component::text(format!("-# {subtitle}")),
        Component::separator(true),
        Component::text(lines),
        Component::separator(false),
        asked.footer(),
    ];
    let color = Some(asked.kind.color());
    Message::components(vec![Component::container(color, parts)])
}

fn place_drawn(emojis: &Emojis, place: usize) -> String {
    match place {
        1..=3 => emojis.draw(&format!(":rank{place}:")),
        _ => format!("**#{place}**"),
    }
}

/// How far in their level a member is, in percent.
fn progress(xp: i64, level: i64, curve: &Curve) -> i64 {
    let begun_at = curve.xp_for(level - 1);
    let asked = match curve.xp_for(level) - begun_at {
        0 => USUAL_XP_ASKED,
        asked => asked,
    };
    share(xp - begun_at, asked)
}

/// `part` of `whole` in percent, from 0 to 100; a half goes up.
fn share(part: i64, whole: i64) -> i64 {
    let percent = part as f64 / whole as f64 * 100.0;
    (percent + 0.5).floor().clamp(0.0, 100.0) as i64
}

fn bar(emojis: &Emojis, percent: i64) -> String {
    let filled = (percent as usize * BAR_LENGTH + 50) / 100;
    let pieces = (0..BAR_LENGTH).map(|at| {
        let state = if at < filled { "Full" } else { "Empty" };
        let side = match at {
            0 => "L",
            _ if at == BAR_LENGTH - 1 => "R",
            _ => "M",
        };
        emojis.draw(&format!(":bar{state}{side}:"))
    });
    pieces.collect()
}
