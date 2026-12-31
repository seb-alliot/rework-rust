//! What the staff is told of its channels every week.
// Bot: channelHealthService.ts, `sendHealthDigest`.
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::channels::to_write_in,
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
};
use guild_channels::health::channel_analysis::{Analysis, JudgedChannel, State};

use crate::shown::MOST_SHOWN;

/// Tells nothing when every channel is fine.
pub async fn send(
    lang: Lang,
    guild_id: &str,
    channel_id: &str,
    analysis: &Analysis,
) -> Result<(), Failed> {
    let mut fields = Vec::new();
    for (state, name) in [
        (State::Overloaded, "overloaded"),
        (State::Underused, "underused"),
        (State::Dead, "dead"),
    ] {
        let channels = analysis.in_state(state);
        if channels.is_empty() {
            continue;
        }
        let key = format!("x3_chealth_digest_{name}");
        let count = channels.len().to_string();
        let lines = channels.into_iter().take(MOST_SHOWN);
        let lines: Vec<String> = lines
            .map(|channel| line(lang, &format!("{key}_line"), channel))
            .collect();
        let title = said_with(lang, &key, &[("count", &count)]);
        fields.push((title, lines.join("\n"), false));
    }
    if fields.is_empty() || to_write_in(guild_id, channel_id).await?.is_none() {
        return Ok(());
    }
    let healthy = analysis.in_state(State::Healthy).len().to_string();
    fields.push((
        said(lang, "x3_chealth_digest_healthy_name"),
        said_with(
            lang,
            "x3_chealth_digest_healthy_value",
            &[("count", &healthy)],
        ),
        true,
    ));
    let days = analysis.settings.analysis_period_days.to_string();
    let digest = Embed {
        title: said(lang, "x3_chealth_digest_title"),
        color: PRIMARY,
        fields,
        footer: Some(said_with(
            lang,
            "x3_chealth_digest_footer",
            &[("days", &days)],
        )),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    // A channel closed to the bot is a choice of the server.
    if let Err(error) = post(channel_id, &Message::embed(digest)).await {
        tracing::warn!(%error, guild_id, channel_id, "récap des salons non envoyé");
    }
    Ok(())
}

fn line(lang: Lang, key: &str, channel: &JudgedChannel) -> String {
    let messages = match channel.status {
        State::Overloaded => format!("{:.0}", channel.avg_msg_per_day),
        State::Dead => format!("{:.2}", channel.avg_msg_per_day),
        _ => format!("{:.1}", channel.avg_msg_per_day),
    };
    let users = format!("{:.0}", channel.unique_users_avg);
    let sure = channel.confidence.unwrap_or_default().to_string();
    let values = [
        ("name", channel.channel_name.as_str()),
        ("perDay", &messages),
        ("users", &users),
        ("confidence", &sure),
    ];
    said_with(lang, key, &values)
}
