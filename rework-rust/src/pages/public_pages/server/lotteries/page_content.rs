//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    TEXTS,
    bot_answers::{Answer, Status},
    not_found_notice, notice_of,
};
use crate::server::{FRAME_TEXTS, Face, Notice, Server};
use base_bot::relay::Refusal;
use dashboard_frame::people::assignable_roles::AssignableRoles;
use page_lotteries::labels::Labels;
use tools::{
    answers::refusal_texts,
    writing::{
        kept_texts::kept_lists,
        local_dates::{DatedText, LocalDate},
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/public_server/lotteries.html` shows.
#[derive(Serialize)]
pub(super) struct LotteriesPage {
    server: Server,
    pub(super) title: String,
    pub(super) description: String,
    list_href: String,
    /// One lottery, shown or not: a link leads back to the list.
    is_one: bool,
    notice: Option<Notice>,
    sections: Vec<Section>,
    detail: Option<Shown>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Section {
    icon: &'static str,
    title: String,
    lotteries: Vec<Shown>,
}

#[derive(Serialize)]
pub(super) struct Shown {
    pub(super) href: String,
    pub(super) title: String,
    pub(super) description: Option<String>,
    pub(super) image: Option<String>,
    pub(super) message_url: Option<String>,
    pub(super) is_open: bool,
    pub(super) status: String,
    /// On its card, in one line.
    pub(super) prizes_line: String,
    pub(super) tickets: String,
    pub(super) participants: String,
    pub(super) participant_count: String,
    /// When it is drawn, for the clock, and the sentence around that clock.
    pub(super) until: String,
    pub(super) draw: DatedText,
    pub(super) draw_end: String,
    pub(super) drawn: LocalDate,
    /// The first ones, on its card.
    pub(super) winners: Vec<Won>,
    pub(super) prizes: Vec<Place>,
    pub(super) offers: Vec<String>,
    pub(super) limits: String,
}

#[derive(Clone, Serialize)]
pub(super) struct Won {
    pub(super) rank: i64,
    pub(super) face: Face,
}

/// A prize, with who won it once drawn.
#[derive(Serialize)]
pub(super) struct Place {
    pub(super) rank: usize,
    pub(super) winner: Option<Won>,
    pub(super) prize: String,
}

impl LotteriesPage {
    pub(super) fn of(guild_id: String, is_one: bool, answer: Result<Answer, Refusal>) -> Self {
        let (answer, notice) = match answer {
            Ok(answer) => {
                let notice = notice_of(&answer, is_one);
                (answer, notice)
            }
            Err(refusal) if is_one && refusal.status == StatusCode::NOT_FOUND => {
                (Answer::default(), Some(not_found_notice()))
            }
            Err(refusal) => {
                let why = refusal_texts::refusal_text(refusal);
                let failed = Notice::failure(text("lot_public_error_title"), why);
                (Answer::default(), Some(failed))
            }
        };
        let list_href = format!("/{guild_id}/lotteries");
        let roles =
            AssignableRoles::named(answer.roles.into_iter().map(|role| (role.id, role.name)));
        let labels = Labels {
            items: &answer.items,
            currency: answer.currency,
            roles: &roles,
        };
        let (open, drawn): (Vec<_>, Vec<_>) = answer
            .lotteries
            .into_iter()
            .partition(|lottery| lottery.status == Status::Open);
        let sections = [
            (open, "clock", "lot_public_section_open"),
            (drawn, "trophy", "lot_public_section_drawn"),
        ]
        .into_iter()
        .filter_map(|(lotteries, icon, name)| {
            let lotteries: Vec<_> = lotteries
                .into_iter()
                .map(|lottery| lottery.shown(&list_href, &labels))
                .collect();
            let count = lotteries.len().to_string();
            (!lotteries.is_empty()).then(|| Section {
                icon,
                title: text_with(name, &[("count", &count)]),
                lotteries,
            })
        })
        .collect();
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        let name = server.said();
        Self {
            title: match &answer.lottery {
                Some(one) => text_with(
                    "lot_public_detail_title",
                    &[("title", &one.title), ("guildName", name)],
                ),
                None => text_with("lot_public_title", &[("guildName", name)]),
            },
            description: text_with("lot_public_meta_desc", &[("guildName", name)]),
            is_one,
            notice,
            sections,
            detail: answer.lottery.map(|one| one.shown(&list_href, &labels)),
            text: kept_lists(&[TEXTS, FRAME_TEXTS]),
            server,
            list_href,
        }
    }
}
