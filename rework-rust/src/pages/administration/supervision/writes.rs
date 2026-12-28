//! What the views of the state of the bot change. The bot does it all but the purge of
//! its errors.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::{
    ai_supervision::{self, ai_supervision},
    bot_status,
    configuration::{self, configuration},
    shards::{self, shards},
};
use administration_frame::{
    visit::Visit,
    writes::{Written, done_by, done_by_bot, drawn_again, only_said, part_of_address},
};
use administration_supervision::bot_errors;
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::{BotStatusSettings, ShardSettings};
use tools::{
    answers::route_answers::query_in,
    forms::htmx_forms::sent_field,
    writing::translated_texts::{number, text, text_with},
};

/// `POST /admin/config/maintenance`: each button sends its own `maintenance`.
pub async fn set_maintenance(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let is_on = sent_field(&request, "maintenance") == "true";
        let body = json!({ "maintenance": is_on });
        done_by_bot(&visit, &request, Method::POST, "/api/admin/config", &body).await?;
        Ok(String::new())
    }
    .await;
    configuration_again(visit, &request, written).await
}

/// `POST /admin/config/errors/remove`: the whole journal.
pub async fn purge_errors(visit: Visit, request: Page) -> Response {
    let written = purge(&visit, &request, String::new()).await;
    configuration_again(visit, &request, written).await
}

/// `POST /admin/config/errors/{group}/remove`: those of a group.
pub async fn purge_group(visit: Visit, request: Page) -> Response {
    // Said even when it is empty, which the rule refuses: it isn't the whole journal.
    let group = format!("?group={}", part_of_address(&request, "group"));
    let written = purge(&visit, &request, group).await;
    configuration_again(visit, &request, written).await
}

/// `query`: which errors, all of them when it is empty.
async fn purge(visit: &Visit, request: &Page, query: String) -> Written {
    let asked = query_in(&format!("/{query}"))?;
    let route = bot_errors::purge(visit.engine(), visit.admin(), asked);
    done_by(request, route).await?;
    Ok(String::new())
}

async fn configuration_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| configuration(visit.asked(), visit);
    drawn_again(visit, request, configuration::PATH, written, draw).await
}

/// `POST /admin/config/bot-status`: what Discord says the bot is doing.
pub async fn save_bot_status(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let body = sent_form_values::<BotStatusSettings>(&request).await?;
        visit
            .send_to_bot(Method::PUT, bot_status::API, &body)
            .await?;
        Ok(text("admin_botstatus_saved"))
    }
    .await;
    only_said(&request, configuration::PATH, written).await
}

/// `POST /admin/shards/save`: the bot restarts at once.
pub async fn save_shards(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let body = sent_form_values::<ShardSettings>(&request).await?;
        let path = format!("{}/reconfigure", shards::API);
        visit.send_to_bot(Method::POST, &path, &body).await?;
        Ok(text("ashd_config_saved"))
    }
    .await;
    only_said(&request, shards::PATH, written).await
}

/// `POST /admin/shards/restart`: all of them.
pub async fn restart_shards(visit: Visit, request: Page) -> Response {
    let path = format!("{}/restart-all", shards::API);
    let written = restart(&visit, &request, &path, text("ashd_restart_all")).await;
    drawn_again(visit, &request, shards::PATH, written, shards).await
}

/// `POST /admin/shards/{shard_id}/restart`
pub async fn restart_shard(visit: Visit, request: Page) -> Response {
    let shard = part_of_address(&request, "shard_id");
    let path = format!("{}/{shard}/restart", shards::API);
    let said = text_with("ashd_restarted", &[("id", &shard)]);
    let written = restart(&visit, &request, &path, said).await;
    drawn_again(visit, &request, shards::PATH, written, shards).await
}

async fn restart(visit: &Visit, request: &Page, path: &str, said: String) -> Written {
    done_by_bot(visit, request, Method::POST, path, &json!({})).await?;
    Ok(said)
}

/// `POST /admin/ai/training/start`: the button of one server sends its `guildId`; the
/// other starts them all.
pub async fn start_training(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let server = sent_field(&request, "guildId");
        let body = if server.is_empty() {
            json!({})
        } else {
            json!({ "guildId": server })
        };
        let path = "/api/admin/aegis/training/sync";
        let answer = done_by_bot(&visit, &request, Method::POST, path, &body).await?;
        let started = answer["started"].as_array().map_or(0, Vec::len);
        Ok(if started == 0 {
            text("admin_aegis_sync_running")
        } else {
            let started = number(started as i64);
            text_with("admin_aegis_sync_started", &[("n", &started)])
        })
    }
    .await;
    let draw = |visit: Visit| ai_supervision(visit.asked(), visit);
    drawn_again(visit, &request, ai_supervision::PATH, written, draw).await
}
