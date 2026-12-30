//! Where the rule of a member comes from. Being in voice and being trusted write the same
//! one on Discord: without remembering which, leaving would take back a right given by hand.
use runique::prelude::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// They were in voice, in a channel where that lets them write.
    Presence,
    /// Someone trusted them.
    Trust,
}

/// Those of a channel, by member. They are gone with the bot: [`super::repair`] finds them
/// again.
#[derive(Clone, Default)]
pub struct Origins(HashMap<String, Origin>);

impl Origins {
    pub fn of(&self, member_id: &str) -> Option<Origin> {
        self.0.get(member_id).copied()
    }

    /// Being there never takes the place of being trusted.
    pub fn mark(&mut self, member_id: &str, origin: Origin) {
        if origin == Origin::Presence && self.of(member_id) == Some(Origin::Trust) {
            return;
        }
        self.0.insert(member_id.to_string(), origin);
    }

    /// For someone no longer trusted, who still writes because they are there.
    pub fn lower_to_presence(&mut self, member_id: &str) {
        self.0.insert(member_id.to_string(), Origin::Presence);
    }

    pub fn forget(&mut self, member_id: &str) {
        self.0.remove(member_id);
    }

    pub(super) fn present(&self) -> impl Iterator<Item = &str> {
        let present = self.0.iter();
        present
            .filter(|(_, origin)| **origin == Origin::Presence)
            .map(|(member_id, _)| member_id.as_str())
    }
}
