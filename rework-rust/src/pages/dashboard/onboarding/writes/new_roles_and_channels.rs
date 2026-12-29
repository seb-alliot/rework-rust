//! What is made for a step that has nothing to offer: the hierarchy of the staff,
//! a channel.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::{
    presets::staff_ladders::ladder,
    server_content::{ServerContent, ServerRole},
    server_language::ServerLanguage,
    steps::staff::{MadeRoles, StaffRoles},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use forms_server_settings::{NewChannel as AskedChannel, StaffLadder};
use guild_server_template::NewChannel;
use tools::forms::{form_choices::Choice, htmx_forms::accepted};

const ROLES: &str = "pages/dashboard/onboarding/steps/_staff_roles.html";

/// `POST …/roles`: the hierarchy picked. Answers the roles to tick, those included.
pub async fn make_staff_roles(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<StaffLadder>(&request, StaffLadder::NAME).await?;
    let language = ServerLanguage::of(&visit).await;
    let body = json!({ "roles": ladder(form.structure(), &form.poles(), language) });
    let made = guild_server_template::make_roles(&visit.engine(), &visit.member, body).await?;

    let mut roles = ServerContent::read(visit.guild_id()).await.roles;
    // Discord may not list yet those just made.
    for role in &made.roles {
        if !roles.iter().any(|known| known.id == role.id) {
            roles.push(ServerRole {
                id: role.id.clone(),
                name: role.name.clone(),
                color: Some(role.color.clone()),
            });
        }
    }
    let listed = StaffRoles::of(
        roles,
        Some(MadeRoles {
            count_created: made.roles.iter().filter(|role| role.created).count(),
            ids: made.roles.into_iter().map(|role| role.id).collect(),
            warnings: made.warnings,
        }),
    );
    Ok(render_page(request, ROLES, None, "listed", &listed))
}

/// `POST …/channel`: one made for what is asked, or already there.
/// Answers it, and the channels to pick from.
pub async fn make_channel(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<AskedChannel>(&request, AskedChannel::NAME).await?;
    let asked = form.body();
    let made = guild_server_template::make_channel(&visit.engine(), &visit.member, asked).await?;
    let NewChannel { id, name, created } = made;
    let mut channels = ServerContent::read(visit.guild_id()).await.channels;
    if !channels.iter().any(|channel| channel.id == id) {
        channels.push(Choice {
            id: id.clone(),
            name: format!("#{name}"),
        });
    }
    let answer = json!({ "id": id, "name": name, "created": created, "channels": channels });
    Ok(Json(answer).into_response())
}
