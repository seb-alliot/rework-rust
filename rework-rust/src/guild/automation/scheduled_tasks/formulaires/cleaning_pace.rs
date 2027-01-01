//! `POST /dashboard/{guild_id}/channels/{channel_id}/config/auto-clean`: how often a
//! channel is emptied, in the sheet of the channel.
use form_shared::page_form::{Sent::Words, page_form};

page_form!(
    /// The bot checks the pace.
    CleaningPace,
    "cleaning_pace",
    &[("cron", Words)],
);
