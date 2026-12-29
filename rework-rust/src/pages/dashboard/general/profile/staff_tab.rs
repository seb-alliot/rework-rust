//! The two tabs of a staff file. It may be held by another server than the one
//! shown: what completes it is read there.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    STAFF_ACTIVITY, STAFF_OVERVIEW,
    saved::{Resignation, ResignationsAnswer, Scorecard, ScorecardAnswer, StaffAnswer},
    staff_activity::StaffActivity,
    staff_overview::StaffOverview,
};
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::InGuild;
use guild_staff::{
    evaluation::weekly_scorecard::{self, MemberInPath},
    team::resignations,
};
use tools::answers::route_answers::read_answer;

/// One of the two, by the tab `active`; neither under the others.
pub(super) async fn staff_tab(
    engine: &AEngine,
    visit: &Visit,
    answer: &StaffAnswer,
    active: &str,
    member_id: &str,
    zone: &Tz,
) -> (Option<StaffOverview>, Option<StaffActivity>) {
    let guild_id = &answer.staff_member.guild_id;
    match active {
        STAFF_OVERVIEW => {
            let resignations = if member_id == visit.member.session.user_id {
                let member = on_server(engine, visit, guild_id).await;
                Some(resignations_of(visit, member).await)
            } else {
                None
            };
            let shown = StaffOverview::of(answer, resignations.as_deref(), zone);
            (Some(shown), None)
        }
        STAFF_ACTIVITY => {
            let week = match on_server(engine, visit, guild_id).await {
                Some(member) => scorecard_of(visit, member, member_id).await,
                None => None,
            };
            let shown = StaffActivity::of(week.as_ref(), &answer.activities, zone);
            (None, Some(shown))
        }
        _ => (None, None),
    }
}

/// The reader, on the server `guild_id`: the one shown or another they may enter.
async fn on_server(engine: &AEngine, visit: &Visit, guild_id: &str) -> Option<InGuild> {
    if guild_id == visit.guild_id() {
        return Some(visit.member.clone());
    }
    visit.member.on_other_server(engine, guild_id).await.ok()
}

/// The resignations `member` handed in, on the server that holds their file.
async fn resignations_of(visit: &Visit, member: Option<InGuild>) -> Vec<Resignation> {
    let Some(member) = member else {
        return Vec::new();
    };
    read_answer::<ResignationsAnswer>(resignations::read(visit.engine(), member))
        .await
        .map(|answer| answer.resignations)
        .unwrap_or_default()
}

/// The week of `user_id`, read as `member` on the server that holds their file.
async fn scorecard_of(visit: &Visit, member: InGuild, user_id: &str) -> Option<Scorecard> {
    let of_member = Path(MemberInPath {
        user_id: user_id.to_string(),
    });
    let asked = weekly_scorecard::read(visit.engine(), member, of_member);
    read_answer::<ScorecardAnswer>(asked).await?.scorecard
}
