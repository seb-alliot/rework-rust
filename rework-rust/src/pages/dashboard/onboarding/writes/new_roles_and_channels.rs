//! What the bot makes for a step that has nothing to offer: the hierarchy of the staff,
//! a channel.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::told;
use crate::{
    presets::staff_ladders::ladder,
    server_content::{ServerContent, ServerRole},
    server_language::ServerLanguage,
    steps::staff::{MadeRoles, StaffRoles},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use forms_server_settings::{NewChannel, StaffLadder};
use tools::forms::{form_choices::Choice, htmx_forms::accepted};

const ROLES: &str = "pages/dashboard/onboarding/steps/_staff_roles.html";

/// `POST …/roles`: the hierarchy picked. Answers the roles to tick, those included.
pub async fn make_staff_roles(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<StaffLadder>(&request, StaffLadder::NAME).await?;
    let language = ServerLanguage::of(&visit).await;
    let body = json!({ "roles": ladder(form.structure(), &form.poles(), language) });
    let answer = visit
        .send_to_bot(Method::POST, "/server-template/roles", &body)
        .await
        .map_err(told)?;
    let made: Vec<&Value> = answer["roles"].as_array().into_iter().flatten().collect();

    let mut roles = ServerContent::read(visit.guild_id()).await.roles;
    // Discord may not list yet those just made.
    for role in &made {
        let id = said(role, "id");
        if !roles.iter().any(|known| known.id == id) {
            roles.push(ServerRole {
                name: said(role, "name"),
                color: role["color"].as_str().map(str::to_owned),
                id,
            });
        }
    }
    let warnings = answer["warnings"].as_array().into_iter().flatten();
    let listed = StaffRoles::of(
        roles,
        Some(MadeRoles {
            ids: made.iter().map(|role| said(role, "id")).collect(),
            count_created: made.iter().filter(|role| role["created"] == true).count(),
            warnings: warnings
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        }),
    );
    Ok(render_page(request, ROLES, None, "listed", &listed))
}

/// `POST …/channel`: one the bot makes for what is asked, or finds there already.
/// Answers it, and the channels to pick from.
pub async fn make_channel(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<NewChannel>(&request, NewChannel::NAME).await?;
    let made = visit
        .send_to_bot(Method::POST, "/server-template/channel", &form.body())
        .await
        .map_err(told)?;
    let (id, name) = (said(&made, "id"), said(&made, "name"));
    let mut channels = ServerContent::read(visit.guild_id()).await.channels;
    if !channels.iter().any(|channel| channel.id == id) {
        channels.push(Choice {
            id: id.clone(),
            name: format!("#{name}"),
        });
    }
    let created = made["created"] == true;
    let answer = json!({ "id": id, "name": name, "created": created, "channels": channels });
    Ok(Json(answer).into_response())
}

fn said(made: &Value, name: &str) -> String {
    made[name].as_str().unwrap_or_default().to_owned()
}
