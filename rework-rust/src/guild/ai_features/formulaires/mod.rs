//! The AI features: `/dashboard/{guild_id}/ai-features`.
mod key_settings;
mod new_key;

pub use key_settings::{KeyLimits, KeyModel};
pub use new_key::NewKey;

use form_shared::page_form::{Field, Sent::Words};

const CHOICE: &[Field] = &[("module", Words), ("choice", Words)];

form_shared::page_form!(
    /// The key a module uses: `choices::choose` saves it.
    ModuleChoice,
    "ai_module",
    CHOICE
);
