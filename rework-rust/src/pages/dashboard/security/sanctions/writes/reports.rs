//! The reports of the sanctions.
use runique::{http::request::Request as Page, prelude::*};

use super::{Place, answer, in_path, sent_field};
use crate::{
    rules::{self, ShownRule},
    saved::{Report, Saved},
};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use guild_moderation::written_reports::{
    new_report::{self, Written},
    report_changes,
};
use state_answer::read_state;
use tools::{forms::htmx_forms::check_token, writing::translated_texts::text};

/// `POST /security/sanctions/list/{sanction_id}/report`
pub async fn create_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sanction = in_path(&request, "sanction_id");
    let place = Place::of(&request).opening(&sanction);
    report_changes::check(&engine.db, &visit.member).await?;
    let created = create(&engine, &visit, &request, &sanction).await;
    answer(&engine, &visit, request, place, created.map(|()| None)).await
}

async fn create(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    sanction: &str,
) -> Result<(), Failure> {
    check_token(request)?;
    let state = state(visit).await?;
    let mut picked = picked_rules(
        request,
        None,
        &rules::enabled_rules(&state.regulation_rules),
    );
    keep_whole(&mut picked);
    let notes = sent_field(request, "additionalNotes").trim();
    let written = Written {
        incident_at: date_in(sent_field(request, "incidentAt")),
        duration_label: sent_field(request, "sanctionDurationLabel")
            .trim()
            .to_string(),
        broken_rules: rules_text(&picked),
        detailed_reason: sent_field(request, "detailedReason").trim().to_string(),
        evidence_links: links(request),
        additional_notes: (!notes.is_empty()).then(|| notes.to_string()),
    };
    new_report::write(engine, &visit.member, sanction, written).await?;
    Ok(())
}

/// `POST /security/sanctions/reports/{report_id}`
pub async fn update_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    report_changes::check(&engine.db, &visit.member).await?;
    let mut place = Place::of(&request);
    let changed = change_report(&engine, &visit, &request).await;
    if let Ok(Some(sanction)) = &changed {
        place = place.opening(sanction);
    }
    let said = changed.map(|_| Some(text("sc_report_updated")));
    answer(&engine, &visit, request, place, said).await
}

/// Changes the report, and gives the sanction it is about.
pub async fn change_report(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<Option<String>, Failure> {
    check_token(request)?;
    let id = in_path(request, "report_id");
    let state = state(visit).await?;
    let report = state.sanction_reports.iter().find(|report| report.id == id);
    let offered = rules::enabled_rules(&state.regulation_rules);
    let mut picked = picked_rules(request, report, &offered);
    keep_whole(&mut picked);
    let notes = sent_field(request, "additionalNotes").trim();
    let changes = report_changes::Changes {
        broken_rules: rules_text(&picked),
        detailed_reason: sent_field(request, "detailedReason").trim().to_string(),
        evidence_links: links(request),
        additional_notes: (!notes.is_empty()).then(|| notes.to_string()),
    };
    report_changes::change(engine, &visit.member, &id, changes).await?;
    Ok(report.and_then(|report| report.sanction_id.clone()))
}

/// An article without a description goes when others have one.
fn keep_whole(picked: &mut Vec<ShownRule>) {
    let is_whole = |rule: &ShownRule| !rule.label.is_empty() && !rule.details.is_empty();
    if picked.iter().any(is_whole) {
        picked.retain(is_whole);
    }
}

async fn state(visit: &Visit) -> Result<Saved, Failure> {
    let state = read_state::<Saved>(visit).await;
    state.ok_or_else(|| Failure::refused(StatusCode::BAD_GATEWAY, &text("save_failed")))
}

/// The articles ticked, among those `offered` and those `report` already names.
fn picked_rules(request: &Page, report: Option<&Report>, offered: &[ShownRule]) -> Vec<ShownRule> {
    let ticked: Vec<&str> = sent_field(request, "rules").split(',').collect();
    let named = report.map(|report| rules::named(&report.broken_rules, offered));
    let named = named.unwrap_or_default().into_iter();
    let gone = named.filter(|rule| !offered.iter().any(|other| other.id == rule.id));
    let all = offered.iter().cloned().chain(gone);
    all.filter(|rule| ticked.contains(&rule.id.as_str()))
        .collect()
}

/// `rules`, as a report keeps them; empty without any.
fn rules_text(rules: &[ShownRule]) -> String {
    if rules.is_empty() {
        return String::new();
    }
    let rules: Vec<&str> = rules.iter().map(|rule| rule.kept.as_str()).collect();
    format!("[{}]", rules.join(","))
}

/// The proofs, one by line: `report_form.js` writes them so.
fn links(request: &Page) -> Vec<String> {
    let links = sent_field(request, "evidenceLinks").lines().map(str::trim);
    let is_web = |link: &&str| {
        let link = link.to_lowercase();
        link.starts_with("http://") || link.starts_with("https://")
    };
    links.filter(is_web).map(str::to_string).collect()
}
