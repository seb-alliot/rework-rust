//! What the panel beside the conversation is made from, asked all at once.

use runique::prelude::*;

use super::{
    Reader, WELLBEING_MODULE,
    bot_answers::{
        Agents, ListAnswer, MemberCase, Row, SummaryAnswer, WellbeingStatus, agents_of, list_at,
    },
};
use dashboard_frame::visit::member_visit::Visit;
use guild_members::member_file::{case, member_profile};
use guild_wellbeing as wellbeing;
use list_pins::PinLists;
use tools::answers::route_answers::{path_with, query_in, read_answer};

/// What is told about who opened the ticket and what may be done with it.
pub(super) struct SideAnswers {
    pub(super) agents: Option<Agents>,
    pub(super) case: Option<MemberCase>,
    pub(super) summary: Option<SummaryAnswer>,
    pub(super) others: Option<ListAnswer>,
    pub(super) wellbeing: Option<WellbeingStatus>,
    pub(super) pins: Option<PinLists>,
}

impl SideAnswers {
    pub(super) async fn read(reader: &Reader<'_>, ticket: &Row) -> Self {
        let visit = reader.visit;
        let user_id = ticket.user_id.as_str();
        let summary_path = format!(
            "/members/{user_id}/summary?days=90&tz={}",
            runique::urlencoding::encode(reader.zone.name())
        );
        // The inbox's search takes the member's id: their tickets, whatever their status.
        let others_path = format!(
            "/tickets?view=all&q={}&limit=8",
            runique::urlencoding::encode(user_id)
        );
        // The bot refuses the cell's API while its module is off.
        let may_transfer = matches!(ticket.status.as_str(), "OPEN" | "CLAIMED" | "CLOSED")
            && !reader.state.is_off(WELLBEING_MODULE);
        let (agents, case, summary, others, wellbeing, pins) = tokio::join!(
            agents_of(visit),
            async {
                if reader.sees_members {
                    let file = case::read(
                        visit.engine(),
                        visit.member.clone(),
                        Path((visit.guild_id().to_string(), user_id.to_string())),
                        Query(case::Asked::default()),
                    );
                    read_answer(file).await
                } else {
                    None
                }
            },
            read_answer(async {
                let member = visit.member.clone();
                let account = path_with("user_id", user_id)?;
                let query = query_in(&summary_path)?;
                member_profile::read_summary(visit.engine(), member, account, query).await
            }),
            list_at(visit, &others_path),
            async {
                if may_transfer {
                    wellbeing_status(visit).await
                } else {
                    None
                }
            },
            PinLists::load(visit, reader.state, "tickets"),
        );
        Self {
            agents,
            case,
            summary,
            others,
            wellbeing,
            pins,
        }
    }
}

async fn wellbeing_status(visit: &Visit) -> Option<WellbeingStatus> {
    read_answer::<WellbeingStatus>(wellbeing::status::read(
        visit.engine(),
        visit.member.clone(),
    ))
    .await
}
