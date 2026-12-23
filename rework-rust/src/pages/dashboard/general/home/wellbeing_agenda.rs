//! « Mes échéances de suivi »: the follow-ups and the tasks of the next seven
//! days the member has in the wellbeing cell, without a word of the cases. Shown
//! to its members only, when something is due.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::guild::wellbeing::my_deadlines;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame::Overview,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{text, text_with},
    },
    staff::planning::clock::{short_day, short_weekday},
};

const MODULE: &str = "wellbeing";

/// `/wellbeing/agenda`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    case_id: String,
    kind: String,
    due_at: DateTime<Utc>,
    overdue: bool,
}

/// What `components/dashboard/wellbeing_agenda.html` shows.
#[derive(Serialize)]
pub struct Agenda {
    title: String,
    dues: Vec<Due>,
}

#[derive(Serialize)]
struct Due {
    icon: &'static str,
    label: String,
    date: String,
    is_overdue: bool,
    href: String,
}

impl Agenda {
    /// `None` without anything due. The bot isn't asked when the module is off:
    /// it would only refuse.
    pub async fn ask(visit: &Visit, state: &Overview, zone: &Tz) -> Option<Self> {
        if state.is_off(MODULE) || !state.may_view(MODULE) {
            return None;
        }
        let Answer { items } =
            read_answer(my_deadlines::read(visit.engine(), visit.member.clone())).await?;
        if items.is_empty() {
            return None;
        }
        Some(Self {
            title: text_with("wb_agenda_title", &[("count", &items.len().to_string())]),
            dues: items
                .into_iter()
                .map(|item| item.shown(visit.guild_id(), zone))
                .collect(),
        })
    }
}

impl Item {
    fn shown(&self, guild_id: &str, zone: &Tz) -> Due {
        let day = self.due_at.with_timezone(zone).date_naive();
        let date = format!("{} {}", short_weekday(day), short_day(day));
        let (icon, label) = if self.kind == "task" {
            ("check-square", "wb_agenda_task")
        } else {
            ("clock", "wb_agenda_review")
        };
        let case = format!("/wellbeing?case={}", urlencoding::encode(&self.case_id));
        Due {
            icon,
            label: text(label),
            date: if self.overdue {
                text_with("wb_agenda_overdue", &[("date", &date)])
            } else {
                date
            },
            is_overdue: self.overdue,
            href: link_to(guild_id, &case),
        }
    }
}
