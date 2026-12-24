//! The forms a server makes: `/dashboard/{guild_id}/custom-forms`.
mod accepted_cap_mode;
mod form_content;
mod form_copy;
mod form_setting;
mod new_form;
mod recruitment_steps;
mod status_panel;

pub use accepted_cap_mode::AcceptedCapMode;
pub use form_content::FormContent;
pub use form_copy::FormCopy;
pub use form_setting::FormSetting;
pub use new_form::NewForm;
pub use recruitment_steps::{MOST_STEPS, RecruitmentSteps};
pub use status_panel::StatusPanel;
