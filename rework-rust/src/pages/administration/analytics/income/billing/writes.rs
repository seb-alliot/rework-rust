//! What `/admin/billing` changes. The bot asks Stripe about a subscription and moves it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, billing};
use administration_frame::{
    visit::Visit,
    writes::{
        answer_of_route, done_by, done_by_bot, drawn_again, part_of_address, said_by,
        same_in_address,
    },
};
use administration_servers::billing as rules;
use base_web::{request::JsonBody, response::Failure};
use form_shared::settings_parts::field_text;
use forms_administration::{ServerPlan, SubscriptionMove};
use tools::forms::htmx_forms::accepted;

/// `POST /admin/billing/{guild_id}/plan`
pub async fn set_plan(visit: Visit, request: Page) -> Response {
    let answer = async {
        let form = accepted::<ServerPlan>(&request, ServerPlan::NAME).await?;
        let server = same_in_address(&request, "guild_id")?;
        let body = json!({
            "plan": field_text(form.forms(), "plan"),
            "reason": field_text(form.forms(), "reason"),
        });
        let route = rules::set_plan(visit.engine(), visit.admin(), server, JsonBody(body));
        answer_of_route(route).await
    }
    .await;
    shown_again(visit, &request, answer).await
}

/// `POST /admin/billing/{guild_id}/resync`
pub async fn resync(visit: Visit, request: Page) -> Response {
    let path = bot_path(&request, "resync");
    let answer = done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await;
    shown_again(visit, &request, answer).await
}

/// `POST /admin/billing/{guild_id}/trial`
pub async fn give_trial_back(visit: Visit, request: Page) -> Response {
    let answer = async {
        let server = same_in_address(&request, "guild_id")?;
        let route = rules::reset_trial(visit.engine(), visit.admin(), server);
        done_by(&request, route).await
    }
    .await;
    shown_again(visit, &request, answer).await
}

/// `POST /admin/billing/{guild_id}/detach`
pub async fn detach(visit: Visit, request: Page) -> Response {
    let answer = async {
        let server = same_in_address(&request, "guild_id")?;
        let route = rules::detach(visit.engine(), visit.admin(), server);
        done_by(&request, route).await
    }
    .await;
    shown_again(visit, &request, answer).await
}

/// `POST /admin/billing/{guild_id}/move`
pub async fn move_subscription(visit: Visit, request: Page) -> Response {
    let answer = async {
        let form = accepted::<SubscriptionMove>(&request, SubscriptionMove::NAME).await?;
        let body = json!({ "targetGuildId": field_text(form.forms(), "targetGuildId") });
        let path = bot_path(&request, "transfer");
        visit.send_to_bot(Method::POST, &path, &body).await
    }
    .await;
    shown_again(visit, &request, answer).await
}

fn bot_path(request: &Page, step: &str) -> String {
    let server = part_of_address(request, "guild_id");
    format!("/api/admin/guilds/{server}/billing/{step}")
}

/// The page, which says what `answer` does.
async fn shown_again(visit: Visit, request: &Page, answer: Result<Value, Failure>) -> Response {
    let written = answer.map(|answer| said_by(&answer));
    let draw = |visit: Visit| billing(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
