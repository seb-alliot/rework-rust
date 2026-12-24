//! `POST /management/member-file/{change}`: a rule of the member's file is saved,
//! taken away or moved. `guild::members::sheet_layout` replaces them all at once.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Asked, PATH, Section,
    member_file_tabs::{LayoutRule, Layouts, NEW},
    refusal, show_page_again, with_query,
};
use base::common::web::{request::JsonBody, response::Failure};
use formulaires::management_center::MemberFileRule;
use guild_core::access::Own;
use guild_members::member_file::sheet_layout;
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say,
    forms::htmx_forms::{check_action, refused, why_refused},
    page::{member_visit::Visit, page_links::link_to},
    writing::translated_texts::text,
};

/// Where a rule is changed. `rule`: the one opened; `moved`: the one that moves.
pub fn sent_to(guild_id: &str, change: &str, rule: &str, moved: Option<usize>) -> String {
    let moved = moved.map(|moved| moved.to_string()).unwrap_or_default();
    with_query(
        format!("{}/member-file/{change}", link_to(guild_id, PATH)),
        &[("rule", rule), ("moved", &moved)],
    )
}

pub async fn change_member_file(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(mut asked) = asked.unwrap_or_default();
    let change = request.get_path("change").unwrap_or_default().to_string();
    let back = asked.address(Section::FicheMembre, visit.guild_id());
    let changed = match rules_of(&visit).await {
        Ok(rules) => changed(&request, &change, rules, &mut asked).await,
        Err(failure) => Err(failure),
    };
    let written = match changed {
        Ok(rules) => save_rules(&visit, rules).await,
        Err(failure) => Err(failure),
    };
    match written {
        Ok(()) => show_page_again(&engine, &visit, request, Section::FicheMembre, &asked).await,
        Err(failure) => Ok(refused(&request, failure, &back).await),
    }
}

/// `rules` once `change` is made; `asked` then opens the same one.
async fn changed(
    request: &Page,
    change: &str,
    mut rules: Vec<LayoutRule>,
    asked: &mut Asked,
) -> Result<Vec<LayoutRule>, Failure> {
    // The rules changed since the page was opened.
    let gone = || Failure::refused(StatusCode::CONFLICT, &text("save_failed"));
    if change == "save" {
        let sent = request.form::<MemberFileRule>(MemberFileRule::NAME);
        let form = match ValidationForm::try_form(sent, request).await {
            Ok(form) => form.into_form(),
            Err(form) => return Err(why_refused(form.forms())),
        };
        if asked.rule.as_deref() == Some(NEW) {
            asked.rule = Some(rules.len().to_string());
            rules.push(LayoutRule::default());
        }
        let rule = asked.opened_rule().and_then(|at| rules.get_mut(at));
        rule.ok_or_else(gone)?.take(&form);
        return Ok(rules);
    }
    check_action(request).await?;
    let opened = asked.opened_rule();
    if change == "delete" {
        let at = opened.filter(|at| *at < rules.len()).ok_or_else(gone)?;
        rules.remove(at);
        asked.rule = None;
        return Ok(rules);
    }
    let from = asked.moved.ok_or_else(gone)?;
    let to = match change {
        "up" => from.checked_sub(1),
        "down" => from.checked_add(1),
        _ => None,
    };
    let to = to
        .filter(|to| *to < rules.len() && from < rules.len())
        .ok_or_else(gone)?;
    rules.swap(from, to);
    asked.rule = opened.map(|opened| {
        let then = if opened == from {
            to
        } else if opened == to {
            from
        } else {
            opened
        };
        then.to_string()
    });
    Ok(rules)
}

async fn rules_of(visit: &Visit) -> Result<Vec<LayoutRule>, Failure> {
    let read = sheet_layout::read(visit.engine(), Own(visit.member.clone()));
    let layouts = read_long_answer_or_say::<Layouts>(read)
        .await
        .map_err(refusal)?;
    Ok(layouts.rules.unwrap_or_default())
}

async fn save_rules(visit: &Visit, rules: Vec<LayoutRule>) -> Result<(), Failure> {
    let write = sheet_layout::save_layout(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(json!({ "rules": rules })),
    );
    read_long_answer_or_say::<Value>(write)
        .await
        .map(|_| ())
        .map_err(refusal)
}
