//! The GIFs: where they come from and where they are posted.
use super::{ContentView, reading::Reading};
use crate::drawing::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    parts::{Bar, bars, share_of},
};
use pages_core::dashboard::shared::{
    figures::measures::Figure,
    page::page_links::channel_sheet,
    writing::translated_texts::{percent, text, text_with},
};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>) {
    let gifs = [
        ("Tenor".to_string(), SERIES[0], seen.count("gifTenor")),
        ("Giphy".to_string(), SERIES[1], seen.count("gifGiphy")),
        (text("anx_gif_upload"), SERIES[2], seen.count("gifUpload")),
        (
            text("anx_gif_other"),
            SERIES_NEUTRAL,
            seen.count("gifOther"),
        ),
    ];
    let total: f64 = gifs.iter().map(|(_, _, value)| value).sum();
    shown.figures = vec![
        Figure::new("anx_gif_kpi_count", written_number(total)),
        seen.share_figure("anx_gif_kpi_share", "typeGif", 1),
        Figure::new(
            "anx_gif_tenor",
            percent(share_of(seen.count("gifTenor"), total), 0),
        ),
        Figure::new(
            "anx_gif_upload",
            percent(share_of(seen.count("gifUpload"), total), 0),
        ),
    ];
    shown.description = text_with(
        "anx_gif_desc",
        &[(
            "share",
            &percent(share_of(seen.count("typeGif"), seen.messages), 1),
        )],
    );
    let values: Vec<f64> = gifs.iter().map(|(_, _, value)| *value).collect();
    shown.items = bars(
        gifs.into_iter()
            .map(|(label, color, value)| Bar {
                label,
                sub: Some(written_number(value)),
                value_label: percent(share_of(value, total), 1),
                color: Some(color),
                ..Bar::default()
            })
            .collect(),
        &values,
        None,
    );
    shown.side = bars(
        seen.answer
            .gif_channels
            .iter()
            .map(|channel| Bar {
                label: channel
                    .name
                    .as_ref()
                    .map_or_else(|| text("anx_channel_deleted"), |name| format!("#{name}")),
                value_label: written_number(channel.count),
                color: Some(SERIES[1]),
                href: channel_sheet(seen.ask.visit.guild_id(), &channel.channel_id),
                ..Bar::default()
            })
            .collect(),
        &seen
            .answer
            .gif_channels
            .iter()
            .map(|channel| channel.count)
            .collect::<Vec<_>>(),
        None,
    );
}
