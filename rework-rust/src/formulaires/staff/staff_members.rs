//! `/dashboard/{guild_id}/staff-management`: who is in the staff, their grades and
//! their clearances, and its polls.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::page_form::{
    Sent::{Json, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

page_form!(
    /// `POST …/new/member`, which the bot writes. The grades in the other poles are
    /// `pole-{id}`: `named_with` reads them.
    NewStaffMember,
    "staff_member",
    &[
        ("userId", Words),
        ("username", Words),
        ("avatarUrl", Words),
        ("grade", Words),
        ("createTestingPeriod", Toggle),
    ],
);

page_form!(
    /// `POST …/members/{user_id}/grade/{way}`, which the bot writes.
    MemberGrade,
    "staff_member_grade",
    &[("grade", Words)],
);

page_form!(
    /// `POST …/members/{user_id}/poles`: a grade in a pole, by the bot.
    MemberPole,
    "staff_member_pole",
    &[("hierarchyId", Words), ("grade", Words)],
);

page_form!(
    /// `POST …/members/{user_id}/levels`: `guild::staff::clearances::change`. Those of
    /// the poles are `poleClearances.{id}`: `named_with` reads them.
    MemberLevels,
    "staff_member_levels",
    &[("generalClearanceId", WordsOrNull)],
);

page_form!(
    /// `POST …/new/poll`, which the bot writes. Its script gives the options in JSON:
    /// one may hold a comma.
    NewPoll,
    "staff_poll",
    &[
        ("title", Words),
        ("description", Words),
        ("options", Json),
        ("closesAt", WordsIfAny),
    ],
);

/// What was filled in the fields whose name starts with `start`, by the rest of it.
pub fn named_with(sent: &StrMap, start: &str) -> Map<String, Value> {
    sent.iter()
        .filter(|(_, value)| !value.trim().is_empty())
        .filter_map(|(name, value)| Some((name.strip_prefix(start)?.to_owned(), json!(value))))
        .collect()
}
