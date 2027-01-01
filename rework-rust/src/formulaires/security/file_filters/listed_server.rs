//! `POST /dashboard/{guild_id}/security/filters/servers/listed`: a server more in the list,
//! from an invitation to it. `guild::raid_protection::other_servers` reads it.
use form_shared::page_form::{Sent::Words, page_form};

page_form!(
    /// The invitation, as it was pasted.
    ListedServer,
    "listed_server",
    &[("invite", Words)],
);
