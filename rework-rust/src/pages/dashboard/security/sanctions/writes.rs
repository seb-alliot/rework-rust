//! What is written from the lists of the sanctions, from their reports and from the
//! settings. A button sends the tab it is in and what that tab is filtered by
//! (`Place`): the page comes back as it was.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    success,
};

use super::{
    appeal_writes,
    history::{Asked, DOSSIER},
    rules::{self, ShownRule},
    saved::{Report, Saved},
    show, tab_named,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::security::{Kind, Setting},
    guild::{
        moderation::{
            ban_appeals, report_changes,
            sanction_changes::{self, Change},
            sanction_import, table_changes,
        },
        settings,
    },
    pages::dashboard::{
        security::{
            answers::{done, from_bot},
            settings_cards::read_sent,
        },
        shared::{
            htmx_forms::{
                check_action, check_token, is_from_htmx, leaving_for, moved_to, refused, saved,
                saying,
            },
            member_visit::{OwnVisit, Visit},
            route_answers::{query_in, read_long_answer_or_say, read_state},
            translated_texts::{text, text_with},
        },
    },
};

/// `POST /security/sanctions/bulk/{change}`: does it to the sanctions picked.
pub async fn change_picked(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(change) = request.get_path("change").and_then(Change::named) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let member = &visit.member;
    sanction_changes::check_change(&engine.db, member, change).await?;
    let changed = if let Err(why) = check_action(&request).await {
        Err(why)
    } else {
        let ids = sent(&request, "sanctionIds").split(',');
        let ids: Vec<&str> = ids.filter(|id| !id.is_empty()).collect();
        sanction_changes::change_many(&engine, member, change, &ids).await
    };
    let said =
        changed.map(|count| Some(text_with("sc_bulk_done", &[("count", &count.to_string())])));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/list/{sanction_id}/remove`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_removal(&engine.db, member).await?;
    let id = in_path(&request, "sanction_id");
    let removed = match check_action(&request).await {
        Ok(()) => sanction_changes::delete_one(&engine, member, &id).await,
        Err(why) => Err(why),
    };
    let said = removed.map(|()| Some(text("sc_infraction_deleted")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/deleted/{deletion_id}/restore`
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_removal(&engine.db, member).await?;
    let id = in_path(&request, "deletion_id");
    let restored = match check_action(&request).await {
        Ok(()) => sanction_changes::restore(&engine, member, &id).await,
        Err(why) => Err(why),
    };
    let said = restored.map(|()| Some(text("sc_trash_restored")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/import`: `rows`, which the page read in a file, as
/// JSON.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_moderation(&engine.db, member).await?;
    let imported = if let Err(why) = check_token(&request) {
        Err(why)
    } else {
        let rows = serde_json::from_str::<Value>(sent(&request, "rows")).unwrap_or_default();
        sanction_import::add(&engine, member, &rows, sent(&request, "source")).await
    };
    let said = imported.map(|imported| {
        let counts = [
            ("imported", imported.added.to_string()),
            ("skipped", imported.already_there.to_string()),
            ("errors", imported.refused.to_string()),
        ];
        let counts = counts
            .each_ref()
            .map(|(name, count)| (*name, count.as_str()));
        Some(text_with("sc_import_result_summary", &counts))
    });
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/list/{sanction_id}/report`: the bot writes it, and
/// announces it on the staff server. It checks who may.
pub async fn create_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sanction = in_path(&request, "sanction_id");
    let place = Place::of(&request).opening(&sanction);
    let created = create(&visit, &request, &sanction).await;
    answer(&engine, &visit, request, place, created.map(|()| None)).await
}

async fn create(visit: &Visit, request: &Page, sanction: &str) -> Result<(), Failure> {
    check_token(request)?;
    let state = state(visit).await?;
    let picked = picked_rules(request, None, &rules::offered(&state.regulation_rules));
    let notes = sent(request, "additionalNotes");
    let body = json!({
        "sanctionId": sanction,
        "incidentAt": sent(request, "incidentAt"),
        "sanctionDurationLabel": sent(request, "sanctionDurationLabel").trim(),
        "brokenRules": written(&picked),
        "detailedReason": sent(request, "detailedReason").trim(),
        "evidenceLinks": links(request),
        "additionalNotes": (!notes.is_empty()).then_some(notes),
    });
    visit
        .send_to_bot(Method::POST, "/sanctions/reports", &body)
        .await
        .map_err(from_bot)?;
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
    let offered = rules::offered(&state.regulation_rules);
    let mut picked = picked_rules(request, report, &offered);
    // As the bot keeps them: an article without a description goes when others have
    // one.
    let is_whole = |rule: &ShownRule| !rule.label.is_empty() && !rule.details.is_empty();
    if picked.iter().any(is_whole) {
        picked.retain(is_whole);
    }
    let notes = sent(request, "additionalNotes").trim();
    let changes = report_changes::Changes {
        broken_rules: written(&picked),
        detailed_reason: sent(request, "detailedReason").trim().to_string(),
        evidence_links: links(request),
        additional_notes: (!notes.is_empty()).then(|| notes.to_string()),
    };
    report_changes::change(engine, &visit.member, &id, changes).await?;
    Ok(report.and_then(|report| report.sanction_id.clone()))
}

async fn state(visit: &Visit) -> Result<Saved, Failure> {
    let state = read_state::<Saved>(visit).await;
    state.ok_or_else(|| Failure::refused(StatusCode::BAD_GATEWAY, &text("save_failed")))
}

/// The articles ticked, among those `offered` and those `report` already names.
fn picked_rules(request: &Page, report: Option<&Report>, offered: &[ShownRule]) -> Vec<ShownRule> {
    let ticked: Vec<&str> = sent(request, "rules").split(',').collect();
    let named = report.map(|report| rules::named(&report.broken_rules, offered));
    let named = named.unwrap_or_default().into_iter();
    let gone = named.filter(|rule| !offered.iter().any(|other| other.id == rule.id));
    let all = offered.iter().cloned().chain(gone);
    all.filter(|rule| ticked.contains(&rule.id.as_str()))
        .collect()
}

/// `rules`, as a report keeps them; empty without any.
fn written(rules: &[ShownRule]) -> String {
    if rules.is_empty() {
        return String::new();
    }
    let rules: Vec<&str> = rules.iter().map(|rule| rule.kept.as_str()).collect();
    format!("[{}]", rules.join(","))
}

/// The proofs, one by line: `report_form.js` writes them so.
fn links(request: &Page) -> Vec<String> {
    let links = sent(request, "evidenceLinks").lines().map(str::trim);
    let is_web = |link: &&str| {
        let link = link.to_lowercase();
        link.starts_with("http://") || link.starts_with("https://")
    };
    links.filter(is_web).map(str::to_string).collect()
}

/// `POST /security/sanctions/{tab}`: the settings of the sanctions, or those of the
/// appeals.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_named(request.get_path("tab").unwrap_or_default());
    let (written, asked, said) = match tab {
        "settings" => (
            write_settings(&engine, &visit, &request).await,
            Asked::default(),
            "sc_settings_saved",
        ),
        "appeals" => (
            appeal_writes::write_config(&engine, &visit, &request).await,
            Asked(vec![("view".to_string(), "config".to_string())]),
            "ba_config_saved",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let page = asked.address(&super::address_of(tab, visit.guild_id()));
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(done(&request, Some(said), &page).await);
    }
    Ok(saved(show(&engine, &visit, request, tab, asked).await?))
}

async fn write_settings(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    let asked = [
        ("moderatorRoleId", Kind::Text),
        ("sanctionAlertChannelId", Kind::Text),
        ("propagateSanctions", Kind::Switch),
        ("sanctionReportEnabled", Kind::Switch),
        ("sanctionReportSkipBots", Kind::Switch),
    ];
    let mut changes = read_sent(request, [], asked.map(setting).into()).await?;
    let channel = &mut changes["sanctionAlertChannelId"];
    if *channel == "" {
        *channel = Value::Null;
    }
    let saved = read_long_answer_or_say::<Value>(settings::write(
        visit.engine(),
        visit.member.clone(),
        JsonBody(Value::Object(changes)),
    ));
    if let Err(why) = saved.await {
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let tables = serde_json::from_str::<Value>(sent(request, "sanctionTables"));
    table_changes::replace(engine, &visit.member, &tables.unwrap_or_default()).await
}

/// `POST /security/sanctions/ban-notice`: whether a ban sends the way to contest
/// it, a setting of the appeals. Its switch shows it already.
pub async fn switch_ban_notice(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let page = super::address_of("settings", visit.guild_id());
    let asked = vec![setting(("notifyOnBanDM", Kind::Switch))];
    let written = match read_sent(&request, [], asked).await {
        Ok(changes) => {
            ban_appeals::save_settings(&engine, &visit.member, &Value::Object(changes)).await
        }
        Err(why) => Err(why),
    };
    match written {
        Err(why) => Ok(refused(&request, why, &page).await),
        Ok(_) if is_from_htmx(&request.headers) => Ok(StatusCode::NO_CONTENT.into_response()),
        Ok(_) => Ok(done(&request, None, &page).await),
    }
}

pub(super) fn setting((name, kind): (&str, Kind)) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}

/// The tab the button is in, and what it is filtered by.
pub(super) struct Place {
    pub tab: &'static str,
    pub asked: Asked,
}

impl Place {
    /// Without the dossier: what it shows is written.
    pub(super) fn of(request: &Page) -> Self {
        let address = format!("/?{}", sent(request, "asked"));
        let asked = query_in::<Vec<(String, String)>>(&address);
        let asked = asked.map_or_else(|_| Asked::default(), |Query(asked)| Asked(asked));
        Self {
            tab: tab_named(sent(request, "tab")),
            asked: asked.without(&DOSSIER),
        }
    }

    fn opening(self, sanction: &str) -> Self {
        Self {
            asked: self.asked.opening(sanction),
            ..self
        }
    }
}

/// The page at `place` once it is written, saying what there is to say, or why it is
/// refused.
pub(super) async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    Place { tab, asked }: Place,
    written: Result<Option<String>, Failure>,
) -> Result<Response, Failure> {
    let page = asked.address(&super::address_of(tab, visit.guild_id()));
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &page));
    }
    let parts = moved_to(show(engine, visit, request, tab, asked).await?, &page);
    Ok(match said {
        Some(said) => saying(parts, &said),
        None => parts,
    })
}

pub(super) fn in_path(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}

pub(super) fn sent<'a>(request: &'a Page, name: &str) -> &'a str {
    request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get(name))
        .map_or("", String::as_str)
}
