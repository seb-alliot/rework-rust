//! `/admin/wrapped/announce/{step}`: the message that tells the servers their Wrapped is
//! out. The bot sends it.
use form_shared::page_form::{Sent, page_form};

page_form!(
    /// `channelId` is only for a test.
    WrappedAnnouncement,
    "wrapped_announcement",
    &[("guild", Sent::Words), ("channelId", Sent::Words)],
);
