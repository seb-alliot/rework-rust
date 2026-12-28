//! `/admin/feedback/{feedback_id}/status` and `/admin/feedback/statuses`: how far reports
//! went. The bot's routes (`admin.ts`), which tell their authors.
use form_shared::page_form::{
    Sent::{Several, Words},
    page_form,
};

page_form!(
    /// The buttons of the status are in the form of `FeedbackReply`: what is typed there
    /// goes with it.
    FeedbackStatus,
    "reply",
    &[("status", Words), ("content", Words)],
);

page_form!(
    /// The reports picked, given the status of the button.
    FeedbackStatuses,
    "feedback_statuses",
    &[("ids", Several), ("status", Words)],
);
