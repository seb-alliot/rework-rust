//! `POST /dashboard/{guild_id}/network/teams/{team_guild_id}/{user_id}`: the grade of a
//! member in the team of a server of the network. Saved with the rules of the staff.
use form_shared::page_form::{Sent::Words, page_form};

page_form!(
    /// The grade picked.
    MemberGrade,
    "network_grade",
    &[("grade", Words)],
);
