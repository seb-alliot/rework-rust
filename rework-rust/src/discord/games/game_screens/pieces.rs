//! A piece of a bag, as a button names it. An identifier takes 36 characters and Discord
//! gives 100 in all: a copy is named alone, since it says which item it is of. The buttons
//! posted before that name both, and are still read.
use runique::prelude::*;

use guild_progression::players::{
    Character,
    copies::{Copies, Progression},
};

/// Instead of a copy, on the buttons that always have a last part.
const PLAIN: &str = "plain";
/// The same on the buttons of the market posted before.
const OLD_PLAIN: &str = "-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// The copies of this item that are neither forged nor enchanted.
    Plain(&'a str),
    /// This very copy.
    Copy(&'a str),
}

impl<'a> Piece<'a> {
    /// `item_id` and `copy_id` as the button carries them, each maybe empty or missing.
    pub fn read(item_id: Option<&'a str>, copy_id: Option<&'a str>) -> Option<Self> {
        let copy_id = copy_id.filter(|id| !["", PLAIN, OLD_PLAIN].contains(id));
        let item_id = item_id.filter(|id| !id.is_empty());
        copy_id.map(Self::Copy).or(item_id.map(Self::Plain))
    }

    /// What a button carries where the item goes.
    pub fn item_part(self) -> &'a str {
        match self {
            Self::Plain(item_id) => item_id,
            Self::Copy(_) => "",
        }
    }

    /// What it carries where the copy goes.
    pub fn copy_part(self) -> &'a str {
        match self {
            Self::Plain(_) => PLAIN,
            Self::Copy(copy_id) => copy_id,
        }
    }

    /// The item, and how the copy was worked on; `None` for a copy that is gone.
    pub async fn found_in(
        self,
        db: &impl ConnectionTrait,
        owner: &(impl Character + ?Sized),
    ) -> Result<Option<(String, Option<Progression>)>, DbErr> {
        match self {
            Self::Plain(item_id) => Ok(Some((item_id.to_string(), None))),
            Self::Copy(copy_id) => {
                let copy = owner.copy_named(db, copy_id).await?;
                Ok(copy.map(|copy| {
                    let progression = Progression::of(&copy);
                    (copy.item_id, Some(progression))
                }))
            }
        }
    }
}
