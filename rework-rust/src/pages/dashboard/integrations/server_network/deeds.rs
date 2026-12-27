//! What the page changes: a network made, a server attached or removed.
use runique::{
    axum::body::Bytes,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, show_page_again, synced_groups::group_named};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{moderation::answers::from_bot, visit::member_visit::Visit};
use forms_network::{AttachedServer, NetworkName};
use guild_core::{
    access::Own,
    network::{founding, leaving},
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_answer_or_why},
    },
    forms::htmx_forms::{check_action, check_token, refused, sent_field, why_refused},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// `POST /network`: founds the network, under the name written.
pub async fn create_network(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = link_to(visit.guild_id(), PATH);
    let form = request.form::<NetworkName>(NetworkName::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let body = Bytes::from(json!({ "name": form.name() }).to_string());
    let founded = founding::save(visit.engine(), Own(visit.member.clone()), body);
    if let Err(refusal) = read_answer_or_why::<Value>(founded).await {
        let failure =
            refusal_texts::refused_saying(refusal, |_| text("toast_network_create_failed"));
        return Ok(refused(&request, failure, &here).await);
    }
    show_page_again(&engine, &visit, request, &text("toast_network_saved"), None).await
}

/// What attaching a server did with its data, as the bot says it.
#[derive(Deserialize)]
struct Merge {
    moved: u64,
    combined: u64,
    kept: Vec<String>,
}

/// `POST /network/guilds`: attaches a server. Only the bot merges its data.
pub async fn attach(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = link_to(visit.guild_id(), PATH);
    let form = request.form::<AttachedServer>(AttachedServer::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let body = json!({ "targetGuildId": form.cleaned::<String>("guild_id") });
    let path = "/billing/network/guilds";
    let mut answer = match visit.send_to_bot(Method::POST, path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let failure = refusal_texts::refused_by_bot(refusal);
            return Ok(refused(&request, failure, &here).await);
        }
    };
    let merge = serde_json::from_value::<Option<Merge>>(answer["merge"].take()).unwrap_or_default();
    let said = match &merge {
        None => text("toast_network_attached"),
        Some(merge) if merge.combined == 0 => text_with(
            "toast_network_merged",
            &[("moved", &merge.moved.to_string())],
        ),
        Some(merge) => text_with(
            "toast_network_merged_combined",
            &[
                ("moved", &merge.moved.to_string()),
                ("combined", &merge.combined.to_string()),
            ],
        ),
    };
    let kept = merge.map_or(0, |merge| merge.kept.len());
    let kept = (kept > 0).then(|| text_with("toast_network_kept", &[("count", &kept.to_string())]));
    show_page_again(&engine, &visit, request, &said, kept).await
}

/// `POST /network/guilds/{target_guild_id}/remove`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("target_guild_id").unwrap_or_default();
    let removed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        leaving::remove(visit.engine(), own, path_with("target_guild_id", id)?).await
    })
    .await;
    if let Err(refusal) = removed {
        let failure =
            refusal_texts::refused_saying(refusal, |_| text("toast_network_remove_failed"));
        let here = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &here).await);
    }
    show_page_again(
        &engine,
        &visit,
        request,
        &text("toast_network_removed"),
        None,
    )
    .await
}

/// `POST /network/guilds/{target_guild_id}/sync`: shares a `group` of data with the main
/// server, or stops. `mode`: what becomes of what the server had, `merge` or `fresh`,
/// given only to share it. Only the bot merges.
pub async fn sync_group(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let id = request.get_path("target_guild_id").unwrap_or_default();
    let group = group_named(sent_field(&request, "group"));
    let (true, Some(group)) = (is_discord_id(id), group) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let mode = Some(sent_field(&request, "mode")).filter(|mode| !mode.is_empty());
    let body = json!({
        "group": group,
        "synced": mode.is_some(),
        "mode": mode.unwrap_or("fresh"),
    });
    let path = format!("/billing/network/guilds/{id}");
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &body).await {
        let here = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, from_bot(refusal), &here).await);
    }
    show_page_again(&engine, &visit, request, &text("toast_network_saved"), None).await
}
