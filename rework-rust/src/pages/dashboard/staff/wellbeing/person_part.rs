//! The file of a person, opened over the page.
use runique::prelude::*;

use super::{PART, PATH, PROFILE, SIGN_IN_AGAIN, texts::TEXTS};
use crate::{
    people::profiles::PersonFile,
    saved::{Customization, NetworkPool, OpenedCase, OpenedProfile, Status, Team},
};
use base::common::web::response::Failure;
use guild_wellbeing as wellbeing;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices,
    page::{member_visit::Visit, page_links::link_to},
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_profile.html` shows.
#[derive(Serialize)]
struct ProfilePart {
    /// `None` when the bot didn't answer.
    file: Option<PersonFile>,
    /// Where what is written about them goes.
    here: String,
    must_sign_in_again: bool,
    text: Texts,
}

/// The file of notes the script opens, read from the bot which writes the
/// opening down. The viewer's own is never asked: the bot keeps it from them.
pub(super) async fn person_file(
    engine: &AEngine,
    visit: Visit,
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
        form_choices::members(&visit, &subjects),
    );
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let file = match (status, opened) {
        (Some(status), Ok(opened)) if status.can_write_cases => {
            let no_custom = Customization::default();
            let custom = status.customization.as_ref().unwrap_or(&no_custom);
            Some(PersonFile::of(
                subject,
                named
                    .get(subject)
                    .map(|member| member.display_name.as_str()),
                opened.profile.as_ref(),
                custom,
                viewer,
                &zone,
            ))
        }
        _ => None,
    };
    let here = link_to(visit.guild_id(), PATH);
    let part = ProfilePart {
        file,
        here: format!("{here}/profiles/{}", urlencoding::encode(subject)),
        must_sign_in_again,
        text: texts(TEXTS),
    };
    Ok(visit.show_part(PROFILE, PART, &part).await)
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
