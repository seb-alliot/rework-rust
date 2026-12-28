//! What a member writes in their own space, `/me`. The bot's routes (`user.ts` and
//! `profile.ts`) hold the limits.
use form_shared::page_form::{
    Sent::{Number, Toggle, WordsOrNull},
    page_form,
};

page_form!(
    /// The member's date on a server.
    BirthdayDate,
    "birthday",
    &[
        ("day", Number),
        ("month", Number),
        ("showInCalendar", Toggle),
    ],
);

page_form!(
    /// What the others read of the member.
    PublicProfile,
    "public_profile",
    &[("bio", WordsOrNull), ("isPublic", Toggle)],
);
