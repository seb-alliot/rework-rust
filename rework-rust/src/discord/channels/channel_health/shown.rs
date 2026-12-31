//! The panel of `/channelhealth analyse`.
use runique::translation::Lang;

use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use discord_shared::{
    language::{said, said_with},
    screens::panels::{PRIMARY, Panel, done},
};
use guild_channels::health::channel_analysis::{Analysis, JudgedChannel, State, Trend};

/// The channels shown in each part.
pub const MOST_SHOWN: usize = 5;

fn word(lang: Lang, name: &str) -> String {
    said(lang, &format!("b4_ch_{name}"))
}

pub fn analysis(lang: Lang, emojis: &Emojis, judged: Option<&Analysis>) -> Message {
    let judged = judged.filter(|analysis| !analysis.channels.is_empty());
    let Some(analysis) = judged else {
        let title = word(lang, "analysis_title");
        return done(emojis, &title, &word(lang, "no_data"));
    };

    let mut texts = vec![summary(lang, analysis)];
    let parts = [
        (State::Overloaded, ":dnd:", "overloaded_header"),
        (State::Dead, ":offline:", "dead_header"),
        (State::Underused, ":idle:", "underused_header"),
    ];
    for (state, icon, title) in parts {
        let channels = analysis.in_state(state);
        if channels.is_empty() {
            continue;
        }
        let lines = channels.into_iter().take(MOST_SHOWN).map(|channel| {
            let details = details(lang, channel);
            format!(":dot: <#{}> - {details}", channel.channel_id)
        });
        let lines: Vec<String> = lines.collect();
        let title = word(lang, title);
        texts.push(format!("**{icon} {title}**\n{}", lines.join("\n")));
    }
    texts.push(busiest(lang, analysis));

    let parts = texts.iter().flat_map(|text| {
        [
            Component::separator(true),
            Component::text(emojis.draw(text)),
        ]
    });
    let days = analysis.settings.analysis_period_days.to_string();
    let count = analysis.channels.len().to_string();
    let counts = [("days", days.as_str()), ("count", &count)];
    let panel = Panel {
        color: PRIMARY,
        title: emojis.draw(&format!(":stats: {}", word(lang, "main_title"))),
        picture: None,
        parts: parts.collect(),
        footer: said_with(lang, "b4_ch_footer", &counts),
    };
    panel.drawn(emojis)
}

/// What makes the channel what it is.
fn details(lang: Lang, channel: &JudgedChannel) -> String {
    let (a_day, users) = (word(lang, "unit_msgday"), word(lang, "unit_users"));
    let (messages, people) = (channel.avg_msg_per_day, channel.unique_users_avg);
    match channel.status {
        State::Overloaded => {
            let sure = channel.confidence.unwrap_or_default();
            format!("{messages:.0} {a_day}, {people:.0} {users} ({sure}%)")
        }
        State::Dead => format!("{messages:.2} {a_day}"),
        _ => format!("{messages:.1} {a_day}, {people:.0} {users}"),
    }
}

/// How many channels are in each state.
fn summary(lang: Lang, analysis: &Analysis) -> String {
    let states = [
        (State::Healthy, ":online:", "status_healthy"),
        (State::Overloaded, ":dnd:", "status_overloaded"),
        (State::Underused, ":idle:", "status_underused"),
        (State::Dead, ":offline:", "status_dead"),
    ];
    let counts = states.map(|(state, icon, name)| {
        let count = analysis.in_state(state).len();
        format!("{icon} **{}**: {count}", word(lang, name))
    });
    format!("**{}**\n{}", word(lang, "summary"), counts.join(" · "))
}

fn busiest(lang: Lang, analysis: &Analysis) -> String {
    let unit = word(lang, "unit_msg");
    let first = analysis.channels.iter().take(MOST_SHOWN).enumerate();
    let lines = first.map(|(at, channel)| {
        let trend = match channel.trend {
            Trend::Up => ":success:",
            Trend::Down => ":error:",
            Trend::Stable => ":dot:",
        };
        let (id, messages) = (&channel.channel_id, channel.total_messages);
        format!(":dot: **{}.** <#{id}> - {messages} {unit} {trend}", at + 1)
    });
    let lines: Vec<String> = lines.collect();
    let title = word(lang, "top_header");
    format!("**:trophy: {title}**\n{}", lines.join("\n"))
}
