//! What the home of the cell reads, each part only for who may read it.
use runique::prelude::*;

use super::SIGN_IN_AGAIN;
use crate::saved::{
    AlertPreviews, CaseHeader, Cases, CustomSources, DistressSignals, EmergencyAccess,
    EmergencyAccesses, EntrustedCases, PanelTexts, Profiles, Resource, Resources, SavedConfig,
    Status, Team,
};
use base_bot::relay::Refusal;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_wellbeing::{self as wellbeing, oversight::emergency_accesses, setup::alert_preview};
use tools::{
    answers::route_answers::{query_in, read_answer, read_answer_or_why},
    forms::form_choices::Choice,
};

pub(super) struct CellAnswers {
    pub(super) cases: Option<Result<Cases, Refusal>>,
    pub(super) resources: Option<Resources>,
    pub(super) accesses: Option<EmergencyAccesses>,
    pub(super) profiles: Option<Profiles>,
    pub(super) panel_texts: Option<PanelTexts>,
    pub(super) channels: Option<Vec<Choice>>,
    pub(super) sources: Option<CustomSources>,
    pub(super) config: Option<SavedConfig>,
    pub(super) previews: Option<AlertPreviews>,
    pub(super) roles: Option<Vec<Choice>>,
    pub(super) team: Option<Team>,
    pub(super) signals: Option<DistressSignals>,
    pub(super) entrusted: Option<EntrustedCases>,
}

impl CellAnswers {
    pub(super) fn must_sign_in_again(&self) -> bool {
        matches!(
            &self.cases,
            Some(Err(refusal)) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
        )
    }

    pub(super) fn shown_cases(&self) -> &[CaseHeader] {
        match &self.cases {
            Some(Ok(answer)) => &answer.cases,
            _ => &[],
        }
    }

    pub(super) fn shown_accesses(&self) -> &[EmergencyAccess] {
        self.accesses.as_ref().map_or(&[], |answer| &answer.logs)
    }

    pub(super) fn shown_resources(&self) -> &[Resource] {
        let answer = self.resources.as_ref();
        answer.map_or(&[], |answer| &answer.resources)
    }
}

/// `read`, only when it is `asked`.
async fn when<T>(asked: bool, read: impl Future<Output = Option<T>>) -> Option<T> {
    if asked { read.await } else { None }
}

pub(super) async fn read_answers(visit: &Visit, status: &Status) -> CellAnswers {
    let member = || visit.member.clone();
    let engine = || visit.engine();
    let in_cell = status.enabled && status.is_team_member;
    let sets = status.can_configure;
    let (
        cases,
        resources,
        accesses,
        profiles,
        panel_texts,
        channels,
        sources,
        config,
        previews,
        roles,
        (team, signals, entrusted),
    ) = tokio::join!(
        when(status.has_case_access, async {
            let cases = read_answer_or_why::<Cases>(async {
                let wanted = query_in("/cases")?;
                wellbeing::cases::reading::case_list::read(engine(), member(), wanted).await
            });
            Some(cases.await)
        }),
        when(
            status.is_team_member,
            read_answer::<Resources>(wellbeing::setup::help::read_resources(engine(), member())),
        ),
        when(
            status.is_director || status.is_team_member,
            read_answer::<EmergencyAccesses>(emergency_accesses::read(engine(), member())),
        ),
        when(
            status.is_team_member && status.can_write_cases,
            read_answer::<Profiles>(wellbeing::people::profiles::read(engine(), member())),
        ),
        when(
            in_cell && status.report_enabled,
            read_answer::<PanelTexts>(wellbeing::setup::help::read_panels(engine(), member())),
        ),
        when(in_cell || sets, server_choices::text_channels(visit)),
        when(
            in_cell,
            read_answer::<CustomSources>(wellbeing::setup::network_words::read_sources(
                engine(),
                member(),
            )),
        ),
        when(
            sets,
            read_answer::<SavedConfig>(wellbeing::setup::settings::read(engine(), member())),
        ),
        when(
            sets,
            read_answer::<AlertPreviews>(alert_preview::read(engine(), member())),
        ),
        when(sets, server_choices::roles(visit)),
        written_from(visit, status),
    );
    CellAnswers {
        cases,
        resources,
        accesses,
        profiles,
        panel_texts,
        channels,
        sources,
        config,
        previews,
        roles,
        team,
        signals,
        entrusted,
    }
}

/// What the page offers to who writes in the cases: the members of the cell a
/// new case may be given to, and what waits above the cases. The last two only
/// answer once the cases are open to the member.
async fn written_from(
    visit: &Visit,
    status: &Status,
) -> (
    Option<Team>,
    Option<DistressSignals>,
    Option<EntrustedCases>,
) {
    if !(status.enabled && status.can_write_cases) {
        return (None, None, None);
    }
    let waiting = async {
        if status.has_case_access {
            tokio::join!(
                read_answer::<DistressSignals>(wellbeing::setup::help::read_signals(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<EntrustedCases>(wellbeing::cases::network::network_cases::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            )
        } else {
            (None, None)
        }
    };
    let (team, (signals, entrusted)) = tokio::join!(
        read_answer::<Team>(wellbeing::people::team::read(
            visit.engine(),
            visit.member.clone()
        )),
        waiting
    );
    (team, signals, entrusted)
}
