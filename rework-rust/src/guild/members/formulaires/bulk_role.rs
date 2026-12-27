//! `POST /dashboard/{guild_id}/members/roles/{deed}`: a role given to the members picked in
//! the list, or taken from them.
use form_shared::page_form::{
    Sent::{Json, Words},
    page_form,
};

page_form!(
    /// `POST /members/bulk-roles`, which the bot does: 50 members at most.
    BulkRole,
    "bulk_role",
    &[("roleId", Words), ("userIds", Json)],
);
