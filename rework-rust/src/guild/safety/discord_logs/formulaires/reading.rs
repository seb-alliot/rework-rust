//! How a member reads the logs, `/dashboard/{guild_id}/logs`.
use form_shared::page_form::{
    Sent::{Toggle, Words},
    page_form,
};

page_form!(
    /// `POST /logs/views`: what the address shows, kept under a name.
    KeptView,
    "log_view",
    &[("name", Words), ("visibility", Words), ("keep_day", Toggle)],
);

page_form!(
    /// `POST /logs/expand`: whether this browser always unfolds everything.
    LogExpansion,
    "log_expansion",
    &[("expand", Toggle)],
);
