//! What the form starts from: nothing, a copy or a saved lottery.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use std::borrow::Cow;

use super::limits::LIMITS;
use crate::answer::{LONGEST, Lottery, SHORTEST};
use tools::writing::translated_texts::text_with;

const USUAL_LENGTH: TimeDelta = TimeDelta::days(7);

/// The lottery the form starts from.
#[derive(Clone, Copy)]
pub enum Start<'a> {
    Blank,
    Copy(&'a Lottery),
    Edit(&'a Lottery),
}

impl<'a> Start<'a> {
    pub(super) fn lottery(self) -> Option<&'a Lottery> {
        match self {
            Self::Blank => None,
            Self::Copy(lottery) | Self::Edit(lottery) => Some(lottery),
        }
    }

    pub(super) fn edited(self) -> Option<&'a Lottery> {
        match self {
            Self::Edit(lottery) => Some(lottery),
            _ => None,
        }
    }

    pub(super) fn title(self) -> Cow<'a, str> {
        match self {
            Self::Blank => "".into(),
            Self::Edit(lottery) => lottery.title.as_str().into(),
            Self::Copy(lottery) => text_with("lot_copy_title", &[("title", &lottery.title)])
                .chars()
                .take(LIMITS.title as usize)
                .collect::<String>()
                .into(),
        }
    }

    /// A copy lasts as long as the first one did.
    pub(super) fn ends_at(self, now: DateTime<Utc>) -> DateTime<Utc> {
        match self {
            Self::Blank => now + USUAL_LENGTH,
            Self::Edit(lottery) => lottery.ends_at,
            Self::Copy(lottery) => {
                let start = lottery.opened_at.unwrap_or(lottery.created_at);
                let length = lottery.ends_at - start;
                let is_accepted = (SHORTEST..=LONGEST).contains(&length);
                now + if is_accepted { length } else { USUAL_LENGTH }
            }
        }
    }
}
