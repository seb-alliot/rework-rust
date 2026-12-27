//! What the bot answers about the follow-up cell, as its routes of
//! `/wellbeing` write it.
mod cases;
mod cell_settings;
mod figures;
mod network;
mod people;

use runique::prelude::*;

pub use cases::{
    Absence, Attachment, CaseHeader, CaseItem, Cases, EmergencyAccess, EmergencyAccesses, Event,
    Note, OpenedCase, ReporterMessage, Task, Team, TeamMember,
};
pub use cell_settings::{
    AlertPreviews, Config, CrisisTask, CustomSource, CustomSources, Customization, NoteTemplate,
    PanelText, PanelTexts, PlanTask, Resource, Resources, SavedConfig, Stage, Status, TaskPlan,
    words_or_none,
};
pub use figures::{CaseFigures, Counted, FileFigures, ReferentLoad, Review};
pub use network::{
    DistressSignal, DistressSignals, EntrustedAnswer, EntrustedCase, EntrustedCases, EntrustedItem,
    NetworkNote, NetworkPool,
};
pub use people::{OpenedProfile, Profile, ProfileHeader, ProfileNote, Profiles};

#[derive(Deserialize, Serialize)]
pub struct Named {
    pub id: String,
    pub label: String,
}
