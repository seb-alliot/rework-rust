//! The forms a server makes: `/dashboard/{guild_id}/custom-forms`.
mod accepted_cap_mode;
mod form_copy;
mod new_form;

pub use accepted_cap_mode::AcceptedCapMode;
pub use form_copy::FormCopy;
pub use new_form::NewForm;
