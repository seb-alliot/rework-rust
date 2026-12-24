//! The emojis, in the messages or as reactions, and their servers.
use super::{
    Asked, ContentView,
    bot_answers::Emoji,
    origins::{origin_color, origin_label, server_bars},
    reading::Reading,
};
use crate::drawing::{
    chart_card::written_number,
    parts::{Bar, Shares, bars, share_of},
};
use pages_core::dashboard::shared::{
    figures::measures::{Figure, PageTab},
    writing::translated_texts::{percent, text},
};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>, asked: &Asked) {
    let is_reactions = asked.emojis.as_deref() == Some("reactions");
    let prefix = if is_reactions { "react" } else { "emoji" };
    let emoji_uses =
        seen.count("emojiUnicode") + seen.count("emojiGuild") + seen.count("emojiExternal");
    let reaction_uses =
        seen.count("reactUnicode") + seen.count("reactGuild") + seen.count("reactExternal");
    let servers = seen
        .answer
        .emoji_servers
        .iter()
        .filter(|server| server.name.is_some() || server.guild_id.is_some())
        .count();
    shown.figures = vec![
        Figure::new("anx_emojis_kpi_uses", written_number(emoji_uses)),
        seen.share_figure("anx_content_kpi_emoji", "withEmoji", 0),
        Figure::new("anx_emojis_kpi_reactions", written_number(reaction_uses)),
        Figure::new("anx_emojis_kpi_servers", written_number(servers as f64))
            .hint(text("anx_emojis_kpi_servers_hint")),
    ];
    shown.modes = [
        ("messages", "anx_emojis_mode_messages"),
        ("reactions", "anx_emojis_mode_reactions"),
    ]
    .into_iter()
    .map(|(mode, label)| PageTab {
        label: text(label),
        icon: "",
        href: seen.ask.settings.href(
            "emojis",
            &[("emojis", (mode == "reactions").then(|| mode.to_string()))],
        ),
        active: (mode == "reactions") == is_reactions,
    })
    .collect();
    shown.shares = Some(Shares::of(vec![
        (
            text("anx_origin_unicode"),
            origin_color("unicode"),
            seen.count(&format!("{prefix}Unicode")),
        ),
        (
            text("anx_origin_guild"),
            origin_color("guild"),
            seen.count(&format!("{prefix}Guild")),
        ),
        (
            text("anx_origin_external"),
            origin_color("external"),
            seen.count(&format!("{prefix}External")),
        ),
    ]));
    let emojis = if is_reactions {
        &seen.answer.reactions
    } else {
        &seen.answer.emojis
    };
    shown.items = emoji_bars(emojis, seen);
    shown.side = server_bars(
        seen.ask.visit.guild_id(),
        if is_reactions {
            &seen.answer.reaction_servers
        } else {
            &seen.answer.emoji_servers
        },
    );
    shown.more = style_bars(seen);
}

/// The emojis, the most used first, and what bans them.
fn emoji_bars(emojis: &[Emoji], seen: &Reading<'_>) -> Vec<Bar> {
    bars(
        emojis
            .iter()
            .map(|emoji| {
                let is_unicode = emoji.origin == "unicode";
                let kind = if is_unicode { "UNICODE" } else { "EMOJI" };
                Bar {
                    label: if is_unicode {
                        emoji.key.clone()
                    } else {
                        format!(":{}:", emoji.name.as_deref().unwrap_or("?"))
                    },
                    sub: (emoji.origin == "external").then(|| {
                        emoji
                            .source_name
                            .clone()
                            .unwrap_or_else(|| text("anx_source_unknown"))
                    }),
                    value_label: written_number(emoji.count),
                    color: Some(origin_color(&emoji.origin)),
                    image: emoji.image_url.clone(),
                    // Without an image, a server's emoji has its id as key: it overflowed the rows.
                    glyph: Some(if is_unicode {
                        emoji.key.clone()
                    } else {
                        ":".to_string()
                    }),
                    tag: Some(origin_label(&emoji.origin)),
                    ban: seen.ban_of(
                        kind,
                        &emoji.key,
                        Some(emoji.name.as_deref().unwrap_or(&emoji.key)),
                        emoji.image_url.as_deref(),
                    ),
                    ..Bar::default()
                }
            })
            .collect(),
        &emojis.iter().map(|emoji| emoji.count).collect::<Vec<_>>(),
        None,
    )
}

/// The animated ones, and the messages made of emojis only.
fn style_bars(seen: &Reading<'_>) -> Vec<Bar> {
    let custom = seen.count("emojiGuild") + seen.count("emojiExternal");
    let animated = share_of(seen.count("emojiAnimated"), custom);
    let only = share_of(seen.count("emojiOnly"), seen.messages);
    bars(
        vec![
            Bar {
                label: text("anx_emoji_style_animated"),
                sub: Some(text("anx_emoji_style_animated_sub")),
                value_label: percent(animated, 1),
                ..Bar::default()
            },
            Bar {
                label: text("anx_emoji_style_only"),
                sub: Some(text("anx_emoji_style_only_sub")),
                value_label: percent(only, 1),
                ..Bar::default()
            },
        ],
        &[animated, only],
        Some(100.0),
    )
}
