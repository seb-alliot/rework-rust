//! The tab « Suivi »: the cases of the member the cell follows, and its notes on
//! them. Each reading leaves a trace: what a case or a file holds is only asked on
//! a click, and drawn alone.
mod bot_answers;
mod opened_part;

use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use crate::member_case::{Case, PATH, WELLBEING};
use base_writing::format::is_discord_id;
use bot_answers::{Cases, Note};
use dashboard_frame::visit::member_visit::Visit;
use guild_wellbeing::cases::case_list;
use opened_part::{Content, asks_to_sign_in};
use tools::{
    answers::route_answers::{query_in, read_answer_or_why},
    page::page_links::link_to,
    writing::local_dates::LocalDate,
};

pub use opened_part::{add_note, open_case, open_notes};

const TEXTS: &[&str] = &[
    "wb_discreet_reveal",
    "wb_profiles_no_note",
    "wb_profiles_sensitive_badge",
    "wb_profiles_sensitive_reveal",
    "wb_reauth_action",
    "wb_reauth_desc",
];

/// What the tab shows before anything is asked.
#[derive(Serialize)]
pub struct Wellbeing {
    /// Under an emergency access, it is only read.
    may_write: bool,
    /// Their own file: a note there would be hidden from who writes it.
    is_own: bool,
    cell: String,
    /// Where what is asked and written goes.
    here: String,
    must_sign_in: bool,
    cases: Vec<Followed>,
}

#[derive(Serialize)]
struct Followed {
    id: String,
    title: String,
    status: String,
    date: LocalDate,
    /// Once it is opened.
    content: Option<Content>,
}

#[derive(Serialize)]
struct ShownNote {
    author: String,
    date: LocalDate,
    content: String,
    is_sensitive: bool,
}

fn shown_notes(notes: Vec<Note>, zone: &Tz) -> Vec<ShownNote> {
    notes.into_iter().map(|note| note.shown(zone)).collect()
}

impl Wellbeing {
    pub async fn ask(case: &Case<'_>, may_write: bool) -> Self {
        let answer = read_answer_or_why::<Cases>(async {
            let wanted = query_in(&format!("/cases?subjectUserId={}", case.id))?;
            let (engine, member) = (case.visit.engine(), case.visit.member.clone());
            case_list::read(engine, member, wanted).await
        });
        let answer = answer.await;
        Self {
            may_write,
            is_own: case.visit.member.session.user_id == case.id,
            cell: link_to(
                case.visit.guild_id(),
                &format!("/{WELLBEING}?profile={}", case.id),
            ),
            here: case.tab(WELLBEING),
            must_sign_in: matches!(&answer, Err(refusal) if asks_to_sign_in(refusal)),
            // As a member without a case, for who isn't in the cell.
            cases: answer
                .map(|answer| answer.cases)
                .unwrap_or_default()
                .into_iter()
                .map(|header| header.shown(case.zone))
                .collect(),
        }
    }
}

/// The member of the address, and the tab.
fn followed(visit: &Visit, request: &Page) -> Option<(String, String)> {
    let id = request.get_path("user_id")?;
    is_discord_id(id).then(|| {
        let path = format!("{PATH}/{id}/case/{WELLBEING}");
        (id.to_string(), link_to(visit.guild_id(), &path))
    })
}
