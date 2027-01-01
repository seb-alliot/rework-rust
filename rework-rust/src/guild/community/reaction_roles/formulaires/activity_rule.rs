//! `POST /dashboard/{guild_id}/reaction-roles/activity`: a role given to who was active
//! enough, in the place of the rule its role had. The bot checks it.
use form_shared::page_form::{
    Sent::{Toggle, Words},
    page_form,
};

page_form!(
    /// The buttons that try a rule and that remove one send it too: refused, it is shown
    /// as it was written.
    ActivityRule,
    "activity_rule",
    &[
        ("role_id", Words),
        ("metric", Words),
        ("threshold", Words),
        ("period_days", Words),
        ("removes_inactive", Toggle),
    ],
);
