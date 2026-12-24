//! The kinds of message, their style and their length.
use super::{ContentView, reading::Reading};
use crate::drawing::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    parts::{Bar, Shares, bars, share_of},
};
use pages_core::dashboard::shared::writing::translated_texts::{percent, text, text_with};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>) {
    shown.figures = vec![
        seen.share_figure("anx_content_kpi_emoji", "withEmoji", 0),
        seen.share_figure("anx_content_kpi_markdown", "withMarkdown", 0),
        seen.share_figure("anx_content_kpi_reaction", "reactedMessages", 0)
            .hint(text("anx_content_kpi_reaction_hint")),
        seen.share_figure("anx_content_kpi_link", "withLink", 0),
        seen.share_figure("anx_content_kpi_media", "withMedia", 0),
    ];
    shown.description = text_with(
        "anx_types_desc",
        &[("count", &written_number(seen.messages))],
    );
    // The colours of the palette in their order; past eight, the rare
    // kinds are put together.
    shown.shares = Some(Shares::of(vec![
        (
            text("anx_type_text"),
            SERIES_NEUTRAL,
            seen.count("typeText"),
        ),
        (text("anx_type_image"), SERIES[0], seen.count("typeImage")),
        (text("anx_type_gif"), SERIES[1], seen.count("typeGif")),
        (text("anx_type_link"), SERIES[2], seen.count("typeLink")),
        (text("anx_type_video"), SERIES[3], seen.count("typeVideo")),
        (
            text("anx_type_sticker"),
            SERIES[4],
            seen.count("typeSticker"),
        ),
        (
            text("anx_type_forward"),
            SERIES[5],
            seen.count("typeForward"),
        ),
        (
            text("anx_type_voice"),
            SERIES[6],
            seen.count("typeVoice") + seen.count("typeAudio"),
        ),
        (
            text("anx_type_other"),
            SERIES[7],
            seen.count("typeFile") + seen.count("typePoll"),
        ),
    ]));
    let styles: Vec<(&str, f64)> = [
        ("styleReply", "anx_style_reply"),
        ("styleMention", "anx_style_mention"),
        ("styleThread", "anx_style_thread"),
        ("styleEdited", "anx_style_edited"),
        ("typeForward", "anx_style_forward"),
    ]
    .into_iter()
    .map(|(key, label)| (label, seen.count(key)))
    .collect();
    shown.items = bars(
        styles
            .iter()
            .map(|(label, value)| Bar {
                label: text(label),
                value_label: percent(share_of(*value, seen.messages), 1),
                color: Some(SERIES[2]),
                ..Bar::default()
            })
            .collect(),
        &styles.iter().map(|(_, value)| *value).collect::<Vec<_>>(),
        None,
    );
    shown.other_shares = Some(Shares::of(vec![
        (text("anx_length_short"), SERIES[0], seen.count("lenShort")),
        (
            text("anx_length_medium"),
            SERIES[1],
            seen.count("lenMedium"),
        ),
        (text("anx_length_long"), SERIES[2], seen.count("lenLong")),
    ]));
}
