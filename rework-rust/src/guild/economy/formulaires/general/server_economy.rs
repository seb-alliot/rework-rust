//! What the page `/dashboard/{guild_id}/economy` sends that no column holds as it is. The
//! limits and the refusals are those of the routes of `guild::economy`.

use form_shared::page_form::{
    Sent::{Several, Words},
    page_form,
};

page_form!(
    /// The pace picked on `/economy-setup`, whose values the page holds.
    PacePick,
    "pace_pick",
    &[("preset", Words)],
);

page_form!(
    /// How hard a part of the game is. `confirmed` once the member accepted what it
    /// changes.
    DifficultyPick,
    "difficulty_pick",
    &[("difficulty", Words), ("confirmed", Words)],
);

page_form!(
    /// The offers in the order the page shows them.
    OfferOrder,
    "offer_order",
    &[("ids", Several)],
);

page_form!(
    /// Why an order is refused.
    OrderRefusal,
    "order_refusal",
    &[("reason", Words)],
);
