//! What the page changes: the rank card, the notes of the managers, the member's
//! resignation and their API keys.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{InPath, PATH, is_member_id, show};
use base_auth::signed_in::SignedIn;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use forms_user::{ManagerNote, RankCard, Resignation};
use guild_core::{
    access::{InGuild, Own},
    user::rank_card,
};
use guild_staff::{
    formulaires::NewApiKey,
    team::{api_keys, manager_notes, new_note, resignation_changes},
};
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    writing::translated_texts::text,
};

/// `POST /profile/rank_card/save`
pub async fn save_rank_card(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<RankCard>(RankCard::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let member = SignedIn(visit.member.session.clone());
            let sent = JsonBody(form.into_form().sent());
            written_by(rank_card::save_rank_card(visit.engine(), member, sent)).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| "rc_saved");
    answer(&engine, &visit, request, written, None).await
}

/// `POST /profile/notes/{member_id}/add?on=`
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member_id = request.get_path("member_id").unwrap_or_default();
    if !is_member_id(member_id) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let form = request.form::<ManagerNote>(ManagerNote::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = JsonBody(form.into_form().sent());
            let about = path_with("staff_user_id", member_id)?;
            match on_staff_server(&engine, &visit, &request).await {
                Ok(member) => written_by(new_note::add(visit.engine(), member, about, sent)).await,
                Err(failure) => Err(failure),
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| "pf_note_added");
    answer(&engine, &visit, request, written, None).await
}

/// `POST /profile/notes/{member_id}/{note_id}/delete?on=`
pub async fn delete_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let note = path_of(json!({
                "staff_user_id": request.get_path("member_id").unwrap_or_default(),
                "note_id": request.get_path("note_id").unwrap_or_default(),
            }))?;
            match on_staff_server(&engine, &visit, &request).await {
                Ok(member) => written_by(manager_notes::remove(visit.engine(), member, note)).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    // Its button said so already, with the way to undo it.
    answer(&engine, &visit, request, written.map(|_| ""), None).await
}

/// `POST /profile/resignation/send?on=`
pub async fn resign(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<Resignation>(Resignation::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = JsonBody(json!({ "reason": form.into_form().reason() }));
            // Anyone in the staff resigns, whatever they may change.
            match there(&engine, &visit, &request).await {
                Ok(member) => {
                    let asked = resignation_changes::ask(visit.engine(), Own(member), sent);
                    written_by(asked).await
                }
                Err(failure) => Err(failure),
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| "pf_resignation_submitted");
    answer(&engine, &visit, request, written, None).await
}

/// `POST /profile/api_keys/create?on=`: the answer shows the key, which no other will.
pub async fn create_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<NewApiKey>(NewApiKey::NAME);
    let written = match on_staff_server(&engine, &visit, &request).await {
        Ok(member) => written_by(api_keys::add_sent(&engine, &member, form, &request)).await,
        Err(failure) => Err(failure),
    };
    let key = written
        .as_ref()
        .ok()
        .and_then(|made| made["fullKey"].as_str())
        .map(str::to_string);
    let written = written.map(|_| "pf_key_created");
    answer(&engine, &visit, request, written, key.as_deref()).await
}

/// `POST /profile/api_keys/{key_id}/revoke?on=`
pub async fn revoke_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let key = path_with("key_id", request.get_path("key_id").unwrap_or_default())?;
            match on_staff_server(&engine, &visit, &request).await {
                Ok(member) => written_by(api_keys::revoke(visit.engine(), member, key)).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|_| "pf_key_revoked");
    answer(&engine, &visit, request, written, None).await
}

/// The server holding the staff, which the form names: the main one of a network may not
/// be the one shown.
fn staff_server<'a>(visit: &'a Visit, request: &'a Page) -> &'a str {
    let named = request.get_query("on").filter(|id| is_member_id(id));
    named.unwrap_or_else(|| visit.guild_id())
}

/// The member on that server.
async fn there(engine: &AEngine, visit: &Visit, request: &Page) -> Result<InGuild, Failure> {
    let server = staff_server(visit, request);
    if server == visit.guild_id() {
        return Ok(visit.member.clone());
    }
    visit.member.on_other_server(engine, server).await
}

/// The same, for what its routes only let those who change the settings write.
async fn on_staff_server(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<InGuild, Failure> {
    let member = there(engine, visit, request).await?;
    if member.access.can_manage_settings() {
        Ok(member)
    } else {
        let why = t("api.admins_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// The tab it was asked from once written, which says it; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<&str, Failure>,
    fresh_key: Option<&str>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok("") => String::new(),
        Ok(said) => text(said),
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) && fresh_key.is_none() {
        return Ok(opened.again(&request, &said).await);
    }
    let mut asked = opened.tab.split('/').filter(|part| !part.is_empty());
    let asked = InPath {
        first: asked.next().map(str::to_string),
        second: asked.next().map(str::to_string),
    };
    let page = show(engine, visit, request, asked, fresh_key).await?;
    Ok(if said.is_empty() {
        page
    } else {
        with_failure_message(page, &said)
    })
}
