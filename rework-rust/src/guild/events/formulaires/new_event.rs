//! `POST /dashboard/{guild_id}/events`: the kind of a new event, a draft until it
//! is published. The rest is written in its editor.
use runique::prelude::*;

use entities_community_life::event::{self, EventType};

const KIND: &str = "kind";

#[form(schema = event, fields = [kind])]
pub struct NewEvent;

impl NewEvent {
    pub const NAME: &'static str = "new_event";

    /// `None` for one that isn't offered.
    pub fn kind(&self) -> Option<EventType> {
        self.cleaned_enum(KIND)
    }
}

// The page draws one button for each kind, all named `kind`.
impl RuniqueForm for NewEvent {}
