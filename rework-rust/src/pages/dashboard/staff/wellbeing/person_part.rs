//! The file of a person, opened over the page.
use runique::{http::request::Request as Page, prelude::*};

use super::{PART, PATH, PROFILE, SIGN_IN_AGAIN, texts::TEXTS};
use crate::{
    people::profiles::PersonFile,
    saved::{NetworkPool, OpenedCase, OpenedProfile, Status, Team},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_profile.html` shows.
#[derive(Serialize)]
struct ProfilePart<'a> {
    /// `None` when the bot didn't answer.
    file: Option<PersonFile<'a>>,
    /// Where what is written about them goes.
    here: String,
    must_sign_in_again: bool,
    text: Texts,
}

/// The file of notes the script opens, read from the bot which writes the
/// opening down. The viewer's own is never asked: the bot keeps it from them.
pub(super) async fn person_file(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    subject: &str,
) -> Result<Response, Failure> {
    let viewer = visit.member.session.user_id.as_str();
    let is_self = subject == viewer;
    let path = format!("/wellbeing/profiles/{}", urlencoding::encode(subject));
    let subjects = [subject];
    let (zone, status, opened, named) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        async {
            if is_self {
                Ok(OpenedProfile { profile: None })
            } else {
                visit.ask_bot_or_why::<OpenedProfile>(&path).await
            }
        },
        named_members::members(visit, &subjects),
    );
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let read = status
        .zip(opened.ok())
        .filter(|(status, _)| status.can_write_cases);
    let file = read.as_ref().map(|(status, opened)| {
        let known = named.get(subject);
        PersonFile::of(
            subject,
            known.map(|member| member.display_name.as_str()),
            opened.profile.as_ref(),
            status.words(),
            viewer,
            &zone,
        )
    });
    let here = link_to(visit.guild_id(), PATH);
    let part = ProfilePart {
        file,
        here: format!("{here}/profiles/{}", urlencoding::encode(subject)),
        must_sign_in_again,
        text: texts(TEXTS),
    };
    Ok(render_page(request, PROFILE, None, PART, &part))
}

/// Who a case may be given to: the cell, and the other cells of the network
/// for a referent there. The bot tells it to who writes in the cases only.
pub(super) async fn written_with(
    visit: &Visit,
    status: &Status,
    opened: &OpenedCase,
) -> (Option<Team>, Option<NetworkPool>) {
    if !status.can_write_cases {
        return (None, None);
    }
    let pool = match opened.item.header.subject_user_id.as_deref() {
        Some(subject) => format!(
            "/wellbeing/network/pool?subjectUserId={}",
            urlencoding::encode(subject)
        ),
        None => "/wellbeing/network/pool".to_string(),
    };
    tokio::join!(
        read_answer::<Team>(wellbeing::people::team::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/team")
        )),
        visit.ask_bot::<NetworkPool>(&pool),
    )
}
