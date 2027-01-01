//! `POST /dashboard/{guild_id}/security/accounts/scan`: looks for the accounts younger
//! than `thresholdDays` among the members.
use form_shared::page_form::{Sent::Words, page_form};

page_form!(
    /// How young an account is to be noticed.
    MemberScan,
    "member_scan",
    &[("thresholdDays", Words)],
);
