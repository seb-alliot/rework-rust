//! What the address picks in the report, and the buttons that change it.
use std::borrow::Cow;

use runique::prelude::*;

use super::{
    Asked, address,
    report::{Finding, Report},
};
use tools::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct Pill<'a> {
    pub(super) label: Cow<'a, str>,
    pub(super) href: String,
    pub(super) is_on: bool,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
}

/// Its label, icon, tone; the entities a tile lists; whether it is wide.
pub(super) fn severity(name: &str) -> (&'static str, &'static str, &'static str, usize, bool) {
    match name {
        "CRITICAL" => ("sax_sev_critical", "alert-octagon", "bad", 12, true),
        "WARNING" => ("sax_sev_warning", "alert-triangle", "warn", 6, false),
        "INFO" => ("sax_sev_info", "info", "info", 6, false),
        _ => ("sax_sev_ok", "shield-check", "ok", 0, false),
    }
}

/// What the address picks in the report.
pub(super) struct Picked<'a> {
    guild: &'a str,
    pub(super) severity: Option<&'a str>,
    pub(super) category: Option<&'a str>,
    pub(super) shows_resolved: bool,
}

impl<'a> Picked<'a> {
    pub(super) fn of(guild: &'a str, asked: &'a Asked, report: &Report) -> Self {
        Self {
            guild,
            severity: asked
                .severity
                .as_deref()
                .filter(|value| ["CRITICAL", "WARNING", "INFO"].contains(value)),
            category: asked
                .category
                .as_deref()
                .filter(|value| report.categories.iter().any(|each| each.category == *value)),
            shows_resolved: asked.resolved.as_deref() == Some("1"),
        }
    }

    pub(super) fn address(
        &self,
        severity: Option<&str>,
        category: Option<&str>,
        resolved: bool,
    ) -> String {
        address(self.guild, severity, category, resolved)
    }

    pub(super) fn shows(&self, finding: &Finding) -> bool {
        (self.shows_resolved || finding.severity != "OK")
            && self.severity.is_none_or(|on| finding.severity == on)
            && self.category.is_none_or(|on| finding.category == on)
    }
}

pub(super) fn severity_pills(picked: &Picked<'_>) -> Vec<Pill<'static>> {
    std::iter::once(Pill {
        label: text("sax_all").into(),
        href: picked.address(None, picked.category, picked.shows_resolved),
        is_on: picked.severity.is_none(),
        icon: "",
        tone: "",
    })
    .chain(["CRITICAL", "WARNING", "INFO"].into_iter().map(|name| {
        let (label, icon, tone, ..) = severity(name);
        let is_on = picked.severity == Some(name);
        Pill {
            label: text(label).into(),
            href: picked.address(
                (!is_on).then_some(name),
                picked.category,
                picked.shows_resolved,
            ),
            is_on,
            icon,
            tone,
        }
    }))
    .collect()
}

/// Shows what is resolved too, or hides it.
pub(super) fn resolved_pill(picked: &Picked<'_>) -> Pill<'static> {
    Pill {
        label: text("sax_show_resolved").into(),
        href: picked.address(picked.severity, picked.category, !picked.shows_resolved),
        is_on: picked.shows_resolved,
        icon: "",
        tone: "",
    }
}
