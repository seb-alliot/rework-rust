//! The formatting of the messages.
use super::{ContentView, reading::Reading};
use crate::drawing::{
    chart_card::written_number,
    parts::{Bar, bars, share_of},
};
use pages_core::dashboard::shared::{
    figures::measures::Figure,
    writing::translated_texts::{percent, text, text_with},
};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>) {
    shown.figures = vec![
        seen.share_figure("anx_content_kpi_markdown", "withMarkdown", 1),
        Figure::new(
            "anx_md_code_block",
            written_number(seen.count("mdCodeBlock")),
        ),
        Figure::new("anx_md_spoiler", written_number(seen.count("mdSpoiler"))),
        Figure::new(
            "anx_md_masked_link",
            written_number(seen.count("mdMaskedLink")),
        ),
    ];
    shown.description = text_with(
        "anx_markdown_desc",
        &[(
            "share",
            &percent(share_of(seen.count("withMarkdown"), seen.messages), 1),
        )],
    );
    let with_markdown = seen.count("withMarkdown");
    let mut marks: Vec<(&str, f64)> = [
        ("mdBold", "anx_md_bold"),
        ("mdItalic", "anx_md_italic"),
        ("mdUnderline", "anx_md_underline"),
        ("mdStrike", "anx_md_strike"),
        ("mdSpoiler", "anx_md_spoiler"),
        ("mdInlineCode", "anx_md_inline_code"),
        ("mdCodeBlock", "anx_md_code_block"),
        ("mdQuote", "anx_md_quote"),
        ("mdHeading", "anx_md_heading"),
        ("mdList", "anx_md_list"),
        ("mdMaskedLink", "anx_md_masked_link"),
        ("mdSubtext", "anx_md_subtext"),
    ]
    .into_iter()
    .map(|(key, label)| (label, seen.count(key)))
    .collect();
    marks.sort_by(|a, b| b.1.total_cmp(&a.1));
    shown.items = bars(
        marks
            .iter()
            .map(|(label, value)| Bar {
                label: text(label),
                value_label: percent(share_of(*value, with_markdown), 1),
                ..Bar::default()
            })
            .collect(),
        &marks.iter().map(|(_, value)| *value).collect::<Vec<_>>(),
        None,
    );
}
