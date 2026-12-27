//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    CLOCK_TEXTS, TEXTS,
    bot_answers::{Answer, Giveaway},
    not_found_notice, notice_of,
};
use crate::server::{FRAME_TEXTS, Face, Notice, Server};
use base_bot::relay::Refusal;
use tools::{
    answers::refusal_texts,
    writing::{
        kept_texts::{kept_as, kept_lists},
        local_dates::{DatedText, LocalDate},
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/public_server/giveaways.html` shows.
#[derive(Serialize)]
pub(super) struct GiveawaysPage {
    server: Server,
    title: String,
    pub(super) description: String,
    list_href: String,
    /// One giveaway, shown or not: a link leads back to the list.
    is_one: bool,
    notice: Option<Notice>,
    figures: Option<Figures>,
    sections: Vec<Section>,
    detail: Option<Shown>,
    clock_texts: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Figures {
    active: usize,
    all: usize,
    participants: i64,
    winners: usize,
}

#[derive(Serialize)]
struct Section {
    icon: &'static str,
    title: String,
    giveaways: Vec<Shown>,
}

#[derive(Serialize)]
pub(super) struct Shown {
    pub(super) href: String,
    pub(super) prize: String,
    pub(super) description: Option<String>,
    pub(super) status: String,
    /// As a `pub-pill`.
    pub(super) tone: &'static str,
    pub(super) is_active: bool,
    /// When it ends, for the clock.
    pub(super) until: String,
    pub(super) ended: LocalDate,
    pub(super) participant_count: i64,
    pub(super) participants: String,
    pub(super) winner_count: i64,
    pub(super) winner_slots: String,
    pub(super) channel: String,
    pub(super) message_url: Option<String>,
    pub(super) rewards: Vec<Reward>,
    pub(super) needs_validation: bool,
    pub(super) winners: Vec<Face>,
    pub(super) are_winners_pending: bool,
    pub(super) creator: Option<Face>,
    pub(super) created: DatedText,
}

#[derive(Serialize)]
pub(super) struct Reward {
    pub(super) icon: &'static str,
    pub(super) text: String,
}

impl GiveawaysPage {
    pub(super) fn of(
        guild_id: String,
        list: String,
        is_one: bool,
        answer: Result<Answer, Refusal>,
    ) -> Self {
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
                let failed = Notice::failure(text("giveaway_public_error_title"), why);
                (Answer::default(), Some(failed))
            }
        };
        let all = answer.giveaways;
        let figures = (!all.is_empty()).then(|| Figures {
            active: all.iter().filter(|one| !one.ended).count(),
            all: all.len(),
            participants: all.iter().map(|one| one.participant_count).sum(),
            winners: all.iter().map(|one| one.winners.len()).sum(),
        });
        let (ended, active): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| one.ended);
        let shown = |giveaways: Vec<Giveaway>| -> Vec<Shown> {
            let giveaways = giveaways.into_iter();
            giveaways.map(|giveaway| giveaway.shown(&list)).collect()
        };
        let sections = [
            ("clock", "giveaway_public_section_active", shown(active)),
            ("trophy", "giveaway_public_section_ended", shown(ended)),
        ]
        .into_iter()
        .filter(|(.., giveaways)| !giveaways.is_empty())
        .map(|(icon, name, giveaways)| Section {
            icon,
            title: text_with(name, &[("count", &giveaways.len().to_string())]),
            giveaways,
        })
        .collect();
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        let name = server.said();
        Self {
            title: match &answer.giveaway {
                Some(one) => text_with(
                    "giveaway_public_detail_page_title",
                    &[("prize", &one.prize), ("guildName", name)],
                ),
                None => text_with("giveaway_public_page_title", &[("guildName", name)]),
            },
            description: text_with("giveaway_public_meta_desc", &[("guildName", name)]),
            is_one,
            notice,
            figures,
            sections,
            detail: answer.giveaway.map(|one| one.shown(&list)),
            clock_texts: kept_as(CLOCK_TEXTS),
            text: kept_lists(&[TEXTS, FRAME_TEXTS]),
            list_href: list,
            server,
        }
    }
}
