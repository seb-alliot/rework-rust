//! `GET /suggestions/items/{suggestion_id}/voters`: who voted for a suggestion and who
//! against, for the dialog that shows it.
use runique::{http::request::Request as Page, prelude::*};

use super::PATH;
use crate::{
    common::response::Failure,
    guild::suggestions::voters as guild_voters,
    pages::dashboard::{
        community::bot_deeds::refused_by,
        layout::page_frame,
        shared::{
            member_visit::{Visit, render_page},
            route_answers::{path_with, read_answer_or_why},
            shown_members::{MemberFiles, ShownMember},
            translated_texts::text,
        },
    },
};

const LISTS: &str = "pages/dashboard/community/_suggestion_voters.html";

#[derive(Deserialize)]
struct Answer {
    up: Vec<Voter>,
    down: Vec<Voter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Voter {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

/// What `_suggestion_voters.html` shows.
#[derive(Serialize)]
struct Voters {
    sides: [Side; 2],
    none: String,
}

#[derive(Serialize)]
struct Side {
    /// `up` or `down`.
    name: &'static str,
    label: String,
    members: Vec<ShownMember>,
}

pub async fn voters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let suggestion = request.get_path("suggestion_id").unwrap_or_default();
    let read = read_answer_or_why::<Answer>(async {
        let named = path_with("suggestion_id", suggestion)?;
        guild_voters::read(visit.engine(), visit.member.clone(), named).await
    });
    let (shell, read) = tokio::join!(page_frame::load(&engine, &visit.member, PATH), read);
    let Answer { up, down } = read.map_err(refused_by)?;
    let Some((_, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let files = MemberFiles::of(&visit, &state);
    let side = |name, label, voters: Vec<Voter>| Side {
        name,
        label: text(label),
        members: voters
            .iter()
            .map(|voter| {
                let (name, avatar) = (voter.name.as_deref(), voter.avatar_url.as_deref());
                files.show(&voter.user_id, name, avatar)
            })
            .collect(),
    };
    let voters = Voters {
        sides: [
            side("up", "suggestions_voters_up", up),
            side("down", "suggestions_voters_down", down),
        ],
        none: text("suggestions_voters_none"),
    };
    Ok(render_page(request, LISTS, None, "voters", &voters))
}
