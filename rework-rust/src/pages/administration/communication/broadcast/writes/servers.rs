//! What each server does of the announcements: follow the source, and where.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::shown_again;
use crate::broadcast::{CHANNELS, PATH, followed::Followed, read_all, show};
use administration_frame::{
    visit::Visit,
    writes::{done_by_bot, part_of_address},
};
use base_web::request::InAddress;
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::BroadcastChannel;
use tools::{
    forms::htmx_forms::{
        is_from_htmx, refused, saying_for_information, saying_partly, sent_field,
        with_failure_message,
    },
    writing::translated_texts::{text, text_with},
};

const SUBSCRIBED: &str = "SUBSCRIBED";

/// `POST /admin/broadcast/servers/{guild_id}/follow`: the button sends the name of its
/// server as `server`. The page changes only when the server didn't follow the source.
pub async fn follow(visit: Visit, request: Page) -> Response {
    let server = part_of_address(&request, "guild_id");
    let path = format!("{CHANNELS}/{server}/subscribe");
    let answer = done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await;
    let answer = match answer {
        Ok(answer) => answer,
        Err(failure) => return refused(&request, failure, PATH).await,
    };
    let guild = sent_field(&request, "server");
    let field = |name: &str| answer[name].as_str();
    let channel = field("channelName").or_else(|| field("channelId"));
    let told = [("guild", guild), ("channel", channel.unwrap_or_default())];
    let status = field("status").unwrap_or_default();
    if status == SUBSCRIBED {
        let said = text_with("cns_bc_subscribed", &told);
        return shown_again(visit, &request, Ok(said)).await;
    }
    let as_it_was = StatusCode::NO_CONTENT.into_response();
    if status == "ALREADY_SUBSCRIBED" {
        let said = text_with("cns_bc_already_subscribed", &told);
        return saying_for_information(as_it_was, &said);
    }
    let no_reason = text("cns_bc_no_compatible_channel");
    let reason = field("reason").unwrap_or(&no_reason);
    let told = [("guild", guild), ("reason", reason)];
    saying_partly(as_it_was, &text_with("cns_bc_subscribe_skipped", &told))
}

/// `POST /admin/broadcast/servers/{guild_id}/channel`: where the server gets them.
pub async fn choose_channel(visit: Visit, request: Page) -> Response {
    let subscription = async {
        let body = sent_form_values::<BroadcastChannel>(&request).await?;
        let server = part_of_address(&request, "guild_id");
        let path = format!("{CHANNELS}/{server}");
        visit.send_to_bot(Method::PUT, &path, &body).await
    }
    .await;
    let subscription = match subscription {
        Ok(mut answer) => answer["subscription"].take(),
        Err(failure) => return refused(&request, failure, PATH).await,
    };
    if !is_from_htmx(&request.headers) {
        return Redirect::to(PATH).into_response();
    }
    let answers = Box::pin(read_all(&visit)).await;
    // The names come with the page read again.
    let server = request.part("guild_id");
    let server = answers.server(server);
    let guild = server.map_or("", |server| server.name.as_str());
    let channel = server.and_then(|server| server.chosen_channel());
    let set = |channel: &str| {
        text_with(
            "cns_bc_channel_set",
            &[("channel", channel), ("guild", guild)],
        )
    };
    let (said, is_whole) = match (channel, subscription["status"].as_str()) {
        (Some(channel), Some(SUBSCRIBED)) => {
            let label = set(channel);
            let said = text_with("cns_bc_channel_set_subscribed", &[("label", &label)]);
            (said, true)
        }
        (Some(channel), Some("FAILED")) => {
            let label = set(channel);
            let reason = subscription["reason"].as_str().unwrap_or_default();
            let told = [("label", label.as_str()), ("reason", reason)];
            (text_with("cns_bc_channel_set_not_subscribed", &told), false)
        }
        (Some(channel), _) => (set(channel), true),
        (None, _) => (
            text_with("cns_bc_channel_removed", &[("guild", guild)]),
            true,
        ),
    };
    let Query(asked) = visit.asked();
    let page = Box::pin(show(asked, visit, answers, Followed::before())).await;
    if is_whole {
        with_failure_message(page, &said)
    } else {
        saying_partly(page, &said)
    }
}
