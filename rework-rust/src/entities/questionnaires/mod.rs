//! The forms and the recruitment.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;
use entities_team::staff_hierarchy;

#[path = "forms/custom_form.rs"]
pub mod custom_form;
#[path = "forms/custom_form_submission.rs"]
pub mod custom_form_submission;
#[path = "recruitment/recruitment_candidature.rs"]
pub mod recruitment_candidature;
#[path = "recruitment/recruitment_form.rs"]
pub mod recruitment_form;
#[path = "recruitment/recruitment_panel.rs"]
pub mod recruitment_panel;
