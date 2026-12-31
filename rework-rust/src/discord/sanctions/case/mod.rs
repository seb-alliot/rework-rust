//! The case of a member, `/casier` and « View case » under many messages: four sections of
//! one panel, with the sanctions given from it and the note of the moderators.
// Bot: memberCaseService.ts; interactionHandler.ts, `parseUserCaseRoute`.
mod account;
mod activity;
pub mod buttons;
pub mod clearing;
pub mod command;
mod elsewhere;
mod frame;
mod groups;
mod kinds;
pub mod panel;
mod read;
mod sanctions;
pub mod sheet;
mod summary;

use base_web::custom_domain::dashboard_url;

/// The sections, by their name in the buttons.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Summary,
    Sanctions,
    Account,
    Activity,
}

impl Section {
    const ALL: [Self; 4] = [
        Self::Summary,
        Self::Sanctions,
        Self::Account,
        Self::Activity,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Summary => "resume",
            Self::Sanctions => "sanctions",
            Self::Account => "identite",
            Self::Activity => "activite",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|section| section.name() == name)
    }

    /// The name of its label, then its emoji.
    fn tab(self) -> (&'static str, &'static str) {
        match self {
            Self::Summary => ("y4_memberCase_tab_resume", "info"),
            Self::Sanctions => ("y4_memberCase_tab_sanctions", "moderation"),
            Self::Account => ("y4_memberCase_tab_identity", "profile"),
            Self::Activity => ("y4_memberCase_tab_activity", "stats"),
        }
    }
}

/// The page of the member on the dashboard.
fn page_of(user_id: &str) -> String {
    format!("{}/members/{user_id}", dashboard_url())
}
