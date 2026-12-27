//! The teams of the servers of the network that have their own grades, managed from the
//! main one. The bot of each server is asked, and checks there what the member may do.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{PATH, TEXTS};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    moderation::answers::from_bot,
    visit::member_visit::{Visit, render_page},
};
use tools::{
    answers::refusal_texts::refusal_text,
    forms::htmx_forms::{check_token, is_from_htmx, refused, saved_form, sent_field},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const PART: &str = "pages/dashboard/integrations/_network_team.html";
pub(super) const TEAMS_PATH: &str = "/network/teams";

/// What `pages/dashboard/integrations/_network_team.html` shows: a team, or the line of a
/// member whose grade was just changed.
#[derive(Serialize)]
struct ShownTeam {
    /// Where a grade is changed, before the id of the member.
    address: String,
    team: Team,
    changed: Option<ShownMember>,
    text: &'static Texts,
}

#[derive(Default, Serialize)]
struct Team {
    error: Option<String>,
    members: Vec<ShownMember>,
    /// In the order of the team.
    grades: Vec<String>,
}

#[derive(Serialize)]
struct ShownMember {
    id: String,
    name: String,
    grade: String,
    label: String,
}

#[derive(Deserialize)]
struct MembersAnswer {
    members: Vec<Member>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    user_id: String,
    display_name: Option<String>,
    username: Option<String>,
    grade: String,
}

#[derive(Deserialize)]
struct RolesAnswer {
    roles: Vec<Role>,
}

#[derive(Deserialize)]
struct Role {
    name: String,
}

/// `GET /network/teams/{team_guild_id}`: asked for once the page is shown.
pub async fn network_team(visit: Visit, request: Page) -> Result<Response, Failure> {
    let guild_id = visit.guild_id();
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&link_to(guild_id, PATH)).into_response());
    }
    let Some(team_id) = id_in(&request, "team_guild_id") else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let team = Team::ask(&visit, &team_id).await;
    Ok(show(request, guild_id, &team_id, team, None))
}

/// `POST /network/teams/{team_guild_id}/{user_id}`: the grade of a member there.
pub async fn change_grade(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_token(&request)?;
    let team_id = id_in(&request, "team_guild_id");
    let (Some(team_id), Some(user_id)) = (team_id, id_in(&request, "user_id")) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let here = link_to(visit.guild_id(), PATH);
    let path = format!("/api/dashboard/guilds/{team_id}/staff/members/{user_id}");
    let body = json!({ "grade": sent_field(&request, "grade") });
    if let Err(refusal) = visit.send_to_bot_at(Method::PATCH, &path, &body).await {
        return Ok(refused(&request, from_bot(refusal), &here).await);
    }
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("network_grade_saved"));
        return Ok(Redirect::to(&here).into_response());
    }
    let mut team = Team::ask(&visit, &team_id).await;
    let at = team.members.iter().position(|member| member.id == user_id);
    let changed = at.map(|at| team.members.swap_remove(at));
    let line = show(request, visit.guild_id(), &team_id, team, changed);
    Ok(saved_form(line))
}

fn id_in(request: &Page, name: &str) -> Option<String> {
    let id = request.get_path(name).filter(|id| is_discord_id(id))?;
    Some(id.to_string())
}

fn show(
    request: Page,
    guild_id: &str,
    team_id: &str,
    team: Team,
    changed: Option<ShownMember>,
) -> Response {
    let shown = ShownTeam {
        address: format!("{}/{team_id}", link_to(guild_id, TEAMS_PATH)),
        team,
        changed,
        text: kept_texts(TEXTS),
    };
    render_page(request, PART, None, "network", &shown)
}

impl Team {
    async fn ask(visit: &Visit, guild_id: &str) -> Self {
        let read = tokio::try_join!(
            visit.ask_bot_of_or_why::<MembersAnswer>(guild_id, "/staff/members"),
            visit.ask_bot_of_or_why::<RolesAnswer>(guild_id, "/staff/roles"),
        );
        let (members, roles) = match read {
            Ok((answer, roles)) => (answer.members, roles.roles),
            Err(refusal) => {
                return Self {
                    error: Some(refusal_text(refusal)),
                    ..Self::default()
                };
            }
        };
        let mut grades: Vec<String> = Vec::new();
        for role in roles {
            if !grades.contains(&role.name) {
                grades.push(role.name);
            }
        }
        Self {
            error: None,
            members: members.into_iter().map(ShownMember::of).collect(),
            grades,
        }
    }
}

impl ShownMember {
    fn of(member: Member) -> Self {
        let named = [member.display_name, member.username];
        let mut named = named.into_iter().flatten().filter(|name| !name.is_empty());
        let name = named.next().unwrap_or_else(|| member.user_id.clone());
        Self {
            label: text_with("network_grade_of", &[("name", &name)]),
            id: member.user_id,
            name,
            grade: member.grade,
        }
    }
}
