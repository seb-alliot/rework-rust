//! The stickers and their servers.
use super::{
    ContentView,
    origins::{origin_color, server_bars},
    reading::Reading,
};
use crate::drawing::{
    chart_card::written_number,
    parts::{Bar, Shares, bars, share_of},
};
use pages_core::dashboard::shared::{
    figures::measures::Figure,
    writing::translated_texts::{percent, text},
};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>) {
    let uses =
        seen.count("stickerGuild") + seen.count("stickerExternal") + seen.count("stickerStandard");
    shown.figures = vec![
        Figure::new("anx_stickers_kpi_uses", written_number(uses)),
        seen.share_figure("anx_stickers_kpi_share", "typeSticker", 1),
        Figure::new(
            "anx_origin_guild",
            percent(share_of(seen.count("stickerGuild"), uses), 0),
        ),
        Figure::new(
            "anx_origin_external",
            percent(share_of(seen.count("stickerExternal"), uses), 0),
        ),
    ];
    shown.shares = Some(Shares::of(vec![
        (
            text("anx_origin_standard"),
            origin_color("standard"),
            seen.count("stickerStandard"),
        ),
        (
            text("anx_origin_guild"),
            origin_color("guild"),
            seen.count("stickerGuild"),
        ),
        (
            text("anx_origin_external"),
            origin_color("external"),
            seen.count("stickerExternal"),
        ),
    ]));
    shown.items = bars(
        seen.answer
            .stickers
            .iter()
            .map(|sticker| Bar {
                label: sticker
                    .name
                    .clone()
                    .unwrap_or_else(|| text("anx_sticker_unnamed")),
                sub: Some(if sticker.origin == "standard" {
                    text("anx_origin_standard")
                } else {
                    sticker
                        .source_name
                        .clone()
                        .unwrap_or_else(|| text("anx_source_unknown"))
                }),
                value_label: written_number(sticker.count),
                color: Some(origin_color(&sticker.origin)),
                image: Some(sticker.image_url.clone()),
                ban: (sticker.origin != "standard")
                    .then(|| {
                        seen.ban_of(
                            "STICKER",
                            &sticker.key,
                            sticker.name.as_deref(),
                            Some(&sticker.image_url),
                        )
                    })
                    .flatten(),
                ..Bar::default()
            })
            .collect(),
        &seen
            .answer
            .stickers
            .iter()
            .map(|sticker| sticker.count)
            .collect::<Vec<_>>(),
        None,
    );
    shown.side = server_bars(seen.ask.visit.guild_id(), &seen.answer.sticker_servers);
}
