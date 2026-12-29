//! The roles of the tiers.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::tab::{PartOfTab, loaded_with_answer};
use crate::{
    Tab,
    answer::RoleSync,
    tab_pages::tier_roles::{self, Sync, TierRoles},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    server_choices,
};
use guild_core::access::Own;
use guild_prestige::{
    formulaires::TierRoleLink,
    inactivity_decay::pass,
    tier_roles::{self as links, catch_up, making, removing},
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_answer, read_answer_or_why, read_long_answer_or_why},
    },
    forms::{
        htmx_forms::{check_action, is_from_htmx, refused, saying_failed, with_failure_message},
        htmx_places::placed_in,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{number, text, text_with},
    },
};

pub(super) const TIER_ROLES: &str = "pages/dashboard/leveling/_prestige_tier_roles.html";

const ROLE_SYNC: &str = "pages/dashboard/leveling/_prestige_role_sync.html";

/// `POST /prestige/echelle/roles/{tier_key}`: the role of a tier, or none.
pub async fn link_role(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tier = request.get_path("tier_key").unwrap_or_default().to_string();
    let form = request.form::<TierRoleLink>(TierRoleLink::NAME);
    let is_saved = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let role = form.role().map(str::to_string);
            read_answer_or_why::<Value>(async {
                let (engine, member) = (visit.engine(), Own(visit.member.clone()));
                let tier = path_with("tier_key", &tier)?;
                match role {
                    Some(role) => {
                        let body = JsonBody(json!({ "roleId": role }));
                        links::link(engine, member, tier, body).await
                    }
                    None => links::unlink(engine, member, tier).await,
                }
            })
            .await
            .is_ok()
        }
        Err(_) => false,
    };
    let said = Some(text("prg_saved"));
    show_roles(&engine, &visit, request, is_saved, said).await
}

/// `POST /prestige/echelle/{deed}`: `provision` makes the roles
/// the tiers lack, `delete` removes those of all the tiers, `sync` gives them to
/// the members, `stop` stops doing so, and `decay` takes the points of the
/// members who are away.
pub async fn change_roles(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    if !["provision", "delete", "sync", "stop", "decay"].contains(&deed.as_str()) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let done = read_long_answer_or_why::<Value>(async {
        let (engine, own) = (visit.engine(), Own(visit.member.clone()));
        match deed.as_str() {
            "provision" => making::make(engine, own).await,
            "delete" => removing::remove_all(engine, own).await,
            "decay" => pass::run(engine, own).await,
            _ => {
                let sent = json!({ "stop": deed == "stop" });
                catch_up::change(engine, own, JsonBody(sent)).await
            }
        }
    })
    .await;
    let said = match done {
        Ok(answer) => result_message(&deed, &answer),
        Err(_) if deed == "decay" => Err(text("prg_save_error")),
        // The route says why in one word.
        Err(refusal) if refusal.status == StatusCode::BAD_REQUEST => {
            Err(tier_roles::reason_of(refusal.message.as_deref()))
        }
        Err(refusal) => Err(refusal_texts::refusal_text(refusal)),
    };
    let said = match said {
        Ok(said) => said,
        Err(why) => {
            let here = Tab::Ladder.address(visit.guild_id());
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return Ok(refused(&request, failure, &here).await);
        }
    };
    show_roles(&engine, &visit, request, true, said).await
}

/// What to say of what was done, or why it wasn't.
fn result_message(deed: &str, answer: &Value) -> Result<Option<String>, String> {
    let count = |name: &str| answer[name].as_i64().unwrap_or(0);
    let filled = |text: &str, names: &[&str]| {
        let counts: Vec<(&str, String)> = names
            .iter()
            .map(|name| (*name, count(name).to_string()))
            .collect();
        let counts: Vec<(&str, &str)> = counts
            .iter()
            .map(|(name, count)| (*name, count.as_str()))
            .collect();
        text_with(text, &counts)
    };
    Ok(match deed {
        "provision" if count("created") > 0 => {
            Some(filled("prg_roles_created", &["created", "kept"]))
        }
        "provision" => Some(text("prg_roles_created_none")),
        "delete" if count("failed") > 0 => {
            Some(filled("prg_roles_deleted_partial", &["deleted", "failed"]))
        }
        "delete" => Some(filled("prg_roles_deleted", &["deleted"])),
        "sync" => {
            let error = answer["error"].as_str();
            if error.is_some() && answer["started"].as_bool() != Some(true) {
                return Err(tier_roles::reason_of(error));
            }
            Some(text("prg_roles_sync_started"))
        }
        "decay" => Some(filled("prg_decay_ran", &["affected", "rpLost"])),
        _ => None,
    })
}

pub(super) async fn show_roles(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_saved: bool,
    said: Option<String>,
) -> Result<Response, Failure> {
    let here = Tab::Ladder.address(visit.guild_id());
    let loaded = match loaded_with_answer(engine, visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let roles = server_choices::roles(visit).await;
    let tiers = loaded
        .overview
        .as_ref()
        .map(|overview| tier_roles::load(overview, roles.as_deref(), &request));
    let part: PartOfTab<Option<TierRoles<'_>>> = PartOfTab {
        shown: tiers,
        address: link_to(visit.guild_id(), crate::PATH),
        may_manage: loaded.may_manage,
        text: kept_texts(crate::texts::TEXTS),
    };
    Ok(told_of(request, TIER_ROLES, &part, is_saved, said, &here).await)
}

/// The part `template` for htmx, else the page it is in, with what to say.
pub(super) async fn told_of<T: Serialize>(
    request: Page,
    template: &str,
    part: &PartOfTab<T>,
    is_saved: bool,
    said: Option<String>,
    here: &str,
) -> Response {
    let failed = (!is_saved).then(|| text("prg_save_error"));
    let said = said.filter(|_| is_saved);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        if let Some(why) = failed {
            error!(request.notices => why);
        }
        return Redirect::to(here).into_response();
    }
    let fragment = render_page(request, template, None, "prestige", part);
    match (failed, said) {
        (Some(why), _) => saying_failed(fragment, &why),
        (None, Some(said)) => with_failure_message(fragment, &said),
        (None, None) => fragment,
    }
}

/// `GET /prestige/echelle/sync-progress`: how far the pass that gives the roles went,
/// asked again while it runs. The whole part comes back once it is over.
pub async fn read_sync(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(sync) = read_answer::<RoleSync>(async {
        catch_up::read(visit.engine(), Own(visit.member.clone())).await
    })
    .await
    else {
        // Asked again later.
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    if sync.running {
        let part = PartOfTab {
            shown: Sync::of(&sync),
            address: link_to(visit.guild_id(), crate::PATH),
            may_manage: true,
            text: kept_texts(crate::texts::TEXTS),
        };
        return Ok(render_page(request, ROLE_SYNC, None, "prestige", &part));
    }
    let part = show_roles(&engine, &visit, request, true, None).await?;
    let part = placed_in("#tier-roles", part);
    // Stopped on the way: there is nothing to sum up.
    if sync.pending == 0 || sync.done < sync.pending {
        return Ok(part);
    }
    let updated = number(sync.updated);
    if sync.failed == 0 {
        let said = text_with("prg_roles_sync_finished", &[("updated", &updated)]);
        return Ok(with_failure_message(part, &said));
    }
    let said = text_with(
        "prg_roles_sync_finished_partial",
        &[("updated", &updated), ("failed", &number(sync.failed))],
    );
    Ok(saying_failed(part, &said))
}
