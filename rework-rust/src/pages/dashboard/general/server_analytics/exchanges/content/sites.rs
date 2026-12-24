//! The sites linked, by family.
use super::{
    ContentView,
    origins::{FAMILIES_SHOWN, family_label},
    reading::Reading,
};
use crate::drawing::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    parts::{Bar, Shares, bars, share_of},
};
use pages_core::dashboard::shared::{
    figures::measures::Figure,
    writing::translated_texts::{percent, text},
};

pub(super) fn show(shown: &mut ContentView, seen: &Reading<'_>) {
    let invites = seen
        .answer
        .domains
        .iter()
        .find(|domain| domain.domain == "discord.gg")
        .map_or(0.0, |domain| domain.count);
    shown.figures = vec![
        seen.share_figure("anx_content_kpi_link", "withLink", 1),
        Figure::new(
            "anx_sites_kpi_messages",
            written_number(seen.count("withLink")),
        ),
        Figure::new(
            "anx_type_link",
            percent(share_of(seen.count("typeLink"), seen.messages), 1),
        )
        .hint(text("anx_sites_kpi_type_hint")),
        Figure::new("anx_sites_kpi_invites", written_number(invites)),
    ];
    let mut families: Vec<(String, f64)> = Vec::new();
    for domain in &seen.answer.domains {
        match families
            .iter_mut()
            .find(|(family, _)| *family == domain.family)
        {
            Some((_, count)) => *count += domain.count,
            None => families.push((domain.family.clone(), domain.count)),
        }
    }
    families.sort_by(|a, b| b.1.total_cmp(&a.1));
    let rest: f64 = families
        .iter()
        .skip(FAMILIES_SHOWN)
        .map(|(_, count)| count)
        .sum();
    let mut parts: Vec<(String, &'static str, f64)> = families
        .iter()
        .take(FAMILIES_SHOWN)
        .enumerate()
        .map(|(at, (family, count))| (family_label(family), SERIES[at], *count))
        .collect();
    if rest > 0.0 {
        parts.push((text("anx_family_other"), SERIES_NEUTRAL, rest));
    }
    shown.other_shares = Some(Shares::of(parts));
    shown.items = bars(
        seen.answer
            .domains
            .iter()
            .map(|domain| Bar {
                label: domain.domain.clone(),
                sub: Some(family_label(&domain.family)),
                value_label: written_number(domain.count),
                ..Bar::default()
            })
            .collect(),
        &seen
            .answer
            .domains
            .iter()
            .map(|domain| domain.count)
            .collect::<Vec<_>>(),
        None,
    );
}
