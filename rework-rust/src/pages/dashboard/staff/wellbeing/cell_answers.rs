//! What the home of the cell reads, each part only for who the bot answers.
use runique::prelude::*;

use crate::{
    saved::{
        AlertPreviews, Cases, CustomSources, DistressSignals, EmergencyAccesses, EntrustedCases,
        PanelTexts, Profiles, Resources, SavedConfig, Status, Team,
    },
    written_from,
};
use base::bot::relay::Refusal;
use guild_wellbeing::{self as wellbeing, oversight::emergency_accesses, setup::alert_preview};
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::{self, Choice},
    page::member_visit::Visit,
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
            Some(visit.ask_bot_or_why::<Cases>("/wellbeing/cases").await)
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
        when(in_cell || sets, form_choices::text_channels(visit)),
        when(
            in_cell,
            read_answer::<CustomSources>(wellbeing::setup::customization::read_sources(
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
        when(sets, form_choices::roles(visit)),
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
