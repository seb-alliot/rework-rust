//! The servers the emojis and the stickers come from, and the families of files.
use super::bot_answers::Server;
use crate::drawing::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    parts::{Bar, bars},
};
use pages_core::dashboard::shared::{
    page::page_links::server_sheet,
    writing::translated_texts::{text, text_with},
};

/// The families of sites shown apart; the others are put together.
pub(super) const FAMILIES_SHOWN: usize = 7;

/// The same colours for the emojis and the stickers: an origin is known
/// everywhere.
pub(super) fn origin_color(origin: &str) -> &'static str {
    match origin {
        "guild" => SERIES[1],
        "external" => SERIES[2],
        _ => SERIES[0],
    }
}

pub(super) fn origin_label(origin: &str) -> String {
    match origin {
        "unicode" => text("anx_origin_unicode"),
        "standard" => text("anx_origin_standard"),
        "guild" => text("anx_origin_guild"),
        "external" => text("anx_origin_external"),
        other => other.to_string(),
    }
}

pub(super) fn family_label(family: &str) -> String {
    text(match family {
        "video" => "anx_family_video",
        "stream" => "anx_family_stream",
        "social" => "anx_family_social",
        "discord_invite" => "anx_family_discord_invite",
        "discord" => "anx_family_discord",
        "code" => "anx_family_code",
        "game" => "anx_family_game",
        "music" => "anx_family_music",
        "tech" => "anx_family_tech",
        "tool" => "anx_family_tool",
        "reference" => "anx_family_reference",
        "image" => "anx_family_image",
        "shop" => "anx_family_shop",
        _ => "anx_family_other",
    })
}

/// The servers the emojis or the stickers come from.
pub(super) fn server_bars(guild_id: &str, servers: &[Server]) -> Vec<Bar> {
    bars(
        servers
            .iter()
            .map(|server| {
                let known = server.name.is_some() || server.guild_id.is_some();
                Bar {
                    label: server.name.clone().unwrap_or_else(|| {
                        text(if server.guild_id.is_some() {
                            "anx_source_private"
                        } else {
                            "anx_source_unknown"
                        })
                    }),
                    sub: Some(text_with(
                        "anx_source_items",
                        &[("count", &written_number(server.items))],
                    )),
                    value_label: written_number(server.count),
                    color: Some(if known { SERIES[2] } else { SERIES_NEUTRAL }),
                    href: server
                        .guild_id
                        .as_deref()
                        .and_then(|id| server_sheet(guild_id, id)),
                    ..Bar::default()
                }
            })
            .collect(),
        &servers
            .iter()
            .map(|server| server.count)
            .collect::<Vec<_>>(),
        None,
    )
}
