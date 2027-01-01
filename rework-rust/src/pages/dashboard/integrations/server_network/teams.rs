//! The teams of the servers of the network that have their own grades, managed from the
//! main one. The member passes the gate of the server the team belongs to: their access to
//! the server of the page gives nothing there.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, TEXTS};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use dashboard_frame::{
    communication::answers::written_by,
    staff::answers::sent_form_and_values,
    visit::member_visit::{Visit, render_page},
};
use forms_network::MemberGrade;
use guild_staff::{
    organisation::roles,
    team::{
        member_changes::{self, MemberInPath},
        members,
    },
};
use tools::{
    answers::{refusal_texts::refusal_text, route_answers::read_answer_or_why},
    forms::htmx_forms::{is_from_htmx, refused, saved_form},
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
    let (_, grade) = sent_form_and_values::<MemberGrade>(&request).await?;
    let team_id = id_in(&request, "team_guild_id");
    let (Some(team_id), Some(user_id)) = (team_id, id_in(&request, "user_id")) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let here = link_to(visit.guild_id(), PATH);
    if let Err(failure) = write_grade(&visit, &team_id, &user_id, Value::Object(grade)).await {
        return Ok(refused(&request, failure, &here).await);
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

async fn write_grade(
    visit: &Visit,
    team_id: &str,
    user_id: &str,
    grade: Value,
) -> Result<(), Failure> {
    let path = format!("/staff/members/{user_id}");
    let member = visit.writing_on(team_id, Method::PATCH, &path).await?;
    let user_id = user_id.to_string();
    written_by(member_changes::change(
        visit.engine(),
        member,
        Path(MemberInPath { user_id }),
        JsonBody(grade),
    ))
    .await?;
    Ok(())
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
        let Extension(engine) = visit.engine();
        let read = tokio::try_join!(
            read_answer_or_why::<MembersAnswer>(async {
                let there = visit.member.on_other_server(&engine, guild_id).await?;
                members::read(visit.engine(), there).await
            }),
            read_answer_or_why::<RolesAnswer>(async {
                let there = visit.member.on_other_server(&engine, guild_id).await?;
                roles::read(visit.engine(), there).await
            }),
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
