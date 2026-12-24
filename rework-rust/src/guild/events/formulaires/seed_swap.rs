//! `POST /dashboard/{guild_id}/events/control/{event_id}/seeds/{seed}`: the seed
//! another one trades its place with.
use runique::prelude::*;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SeedSwap {
    pub form: Forms,
}

const OTHER: &str = "other";

impl SeedSwap {
    pub const NAME: &'static str = "seed_swap";

    pub fn other(&self) -> Option<i64> {
        self.cleaned(OTHER)
    }
}

impl FormAccess for SeedSwap {
    impl_form_access!();

    // Drawn by the page: there is one list for each seed.
    fn register_fields(form: &mut Forms) {
        form.field(&NumericField::integer(OTHER).min_i64(1, ""));
        form.field_required(OTHER, true);
    }
}

impl RuniqueForm for SeedSwap {}
