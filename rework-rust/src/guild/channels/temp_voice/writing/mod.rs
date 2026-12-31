//! Who writes in the chat of a channel.
mod changing;
mod given;
mod origins;
mod presence;

use runique::translation::Lang;

pub use self::{
    changing::{Transition, change_of_mode, silenced},
    given::{given_to_role, given_to_trusted, owner_kept_in},
    origins::{Origin, Origins},
    presence::{
        Leaving, Repair, WRITES_NO_MORE, WRITES_WHILE_PRESENT, entered, left, no_longer_trusted,
        repair,
    },
};
use crate::{
    names::named,
    open::TempChannel,
    rights::{ChannelRules, Said, change_to, from_category, said_of, writing_of_owner},
};
use base_discord::{
    rights::permissions::{CONNECT, SEND_MESSAGES},
    server_content::channel_rules::RuleChange,
};
use base_writing::bot_texts::said;

/// The choice of the menu that gives the chat back to the category. It isn't a mode: the
/// channel then has none.
pub const INHERITED: &str = "inherit";

/// The emoji of [`WriteMode::Everyone`]: the bot has none of its own for it.
pub const EVERYONE_EMOJI: &str = "🌍";

named! {
    /// In the order of the menu.
    WriteMode {
        Everyone = "everyone",
        /// Writing follows being there.
        InVoice = "inVoice",
        OwnerOnly = "ownerOnly",
        /// Not even the owner.
        Nobody = "nobody",
    }
}

impl WriteMode {
    /// What `value`, sent by the menu, chooses; `None` for the category. One nobody knows
    /// is everyone, never a more closed mode than was asked.
    pub fn chosen(value: &str) -> Option<Self> {
        (value != INHERITED).then(|| Self::named(value).unwrap_or(Self::Everyone))
    }

    pub fn label(self, lang: Lang) -> String {
        self.text(lang, "label")
    }

    /// The line under it in the menu.
    pub fn description(self, lang: Lang) -> String {
        self.text(lang, "desc")
    }

    fn text(self, lang: Lang, which: &str) -> String {
        let mode = self.name().to_lowercase();
        said(lang, &format!("panel_tempvoice_mode_{mode}_{which}"))
    }

    /// The mode of a channel: the one set, else the one its rules show.
    /// `may_everyone_write` is what `@everyone` holds there in the end, category included,
    /// when it is known. Being in voice leaves no trace in the rules: it reads as nobody.
    pub fn in_fact(
        channel: &TempChannel,
        rules: &ChannelRules,
        may_everyone_write: Option<bool>,
    ) -> Self {
        if let Some(mode) = channel.write_mode {
            return mode;
        }
        let is_denied = rules.of_everyone().1 & SEND_MESSAGES != 0;
        if !is_denied && may_everyone_write != Some(false) {
            Self::Everyone
        } else if rules.of(&channel.owner_id).0 & SEND_MESSAGES != 0 {
            Self::OwnerOnly
        } else {
            Self::Nobody
        }
    }
}

/// Where a mode is set.
pub struct Place<'a> {
    pub rules: &'a ChannelRules,
    pub is_owner_present: bool,
    pub everyone_in_category: Said,
    pub owner_in_category: Said,
}

/// The rules a mode asks for. The owner's goes first: refused between the two, the other
/// way round would leave them silent at home.
pub struct ModeRules {
    pub owner: RuleChange,
    pub everyone: RuleChange,
}

/// The rules of `mode`, or without one those of the category.
pub fn rules_of(mode: Option<WriteMode>, place: &Place<'_>) -> ModeRules {
    let from_owners_category = || from_category(SEND_MESSAGES, place.owner_in_category);
    let Some(mode) = mode else {
        let is_locked = place.rules.of_everyone().1 & CONNECT != 0;
        return ModeRules {
            owner: from_owners_category(),
            // The lock keeps what it denies.
            everyone: if is_locked {
                change_to(SEND_MESSAGES, Some(false))
            } else {
                from_category(SEND_MESSAGES, place.everyone_in_category)
            },
        };
    };
    let owner = match mode {
        WriteMode::Everyone | WriteMode::OwnerOnly => writing_of_owner(place.owner_in_category),
        // The only mode that denies it to them by name.
        WriteMode::Nobody => change_to(SEND_MESSAGES, Some(false)),
        WriteMode::InVoice if place.is_owner_present => writing_of_owner(place.owner_in_category),
        // A member like any other: writing comes and goes with them.
        WriteMode::InVoice => from_owners_category(),
    };
    // Everyone is allowed, not left to the category, which may deny it.
    let everyone = change_to(SEND_MESSAGES, Some(mode == WriteMode::Everyone));
    ModeRules { owner, everyone }
}

/// What a rule says of writing, for the exceptions, the journal and the roles.
pub fn writes(rule: Said) -> Option<bool> {
    said_of(SEND_MESSAGES, rule)
}
