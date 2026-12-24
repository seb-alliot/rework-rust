//! The addresses this crate answers, under `/api/dashboard/updates`.
use runique::prelude::*;

use super::{leave_feedback, read, vote};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/updates" => get(read), name = "updates",
        "/api/dashboard/updates/{update_id}/vote" => post(vote), name = "update_vote",
        "/api/dashboard/updates/{update_id}/feedback" => post(leave_feedback), name = "update_feedback",
    }
}
