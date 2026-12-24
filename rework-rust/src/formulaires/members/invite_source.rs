//! `POST /dashboard/{guild_id}/invitations/links/{code}/source`: where an invite
//! link was shared (`guild::members::invitation_links`).
use runique::prelude::*;

use crate::{entities::guild_invite, formulaires::shared::leave_labels_to_page};

const SOURCE: &str = "source_label";
/// A provenance's name is at most that long, as the bot takes it.
pub const LONGEST_SOURCE: u32 = 60;

// Drawn by the page: in a row of its table, above it, and in the sheet of the link.
#[form(schema = guild_invite, fields = [source_label])]
pub struct InviteSource;

impl InviteSource {
    /// The address names the link by its code: the handler finds it.
    pub const NAME: &'static str = "invite_source";

    /// `None` takes the name out.
    pub fn name(&self) -> Option<String> {
        self.cleaned::<String>(SOURCE)
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
    }
}

impl RuniqueForm for InviteSource {
    fn customize(form: &mut Forms) {
        form.field(&TextField::text(SOURCE).max_length(LONGEST_SOURCE, ""));
        leave_labels_to_page(form);
    }
}
