//! What the sanctions of the period add up to.
use runique::prelude::*;

use super::{ListedModeratorTrend, ListedRepeatOffender, SanctionTypeTrend, rows::Given};
use crate::{reading::periods::days_between, share};
use base_writing::format::iso_date;
use entities_sanctions::sanction::SanctionType;

/// The kinds in the order they are shown.
const KINDS: [&str; 7] = [
    "WARN", "KICK", "TIMEOUT", "TEMP_BAN", "BAN", "SOFTBAN", "JAIL",
];

/// The place of a kind among those shown.
fn place_of(kind: &SanctionType) -> usize {
    match kind {
        SanctionType::Warn => 0,
        SanctionType::Kick => 1,
        SanctionType::Timeout => 2,
        SanctionType::TempBan => 3,
        SanctionType::Ban => 4,
        SanctionType::Softban => 5,
        SanctionType::Jail => 6,
    }
}

#[derive(Default)]
pub(super) struct Moderator<'a> {
    pub(super) tag: Option<&'a str>,
    pub(super) count: i64,
    kinds: [i64; 7],
}

impl<'a> Moderator<'a> {
    pub(super) fn shown(
        &self,
        user_id: &'a str,
        name: Option<&'a str>,
        previous: i64,
        total: i64,
    ) -> ListedModeratorTrend<'a> {
        let given = KINDS.into_iter().zip(self.kinds);
        ListedModeratorTrend {
            user_id,
            name: name.or(self.tag),
            count: self.count,
            previous,
            types: given.filter(|(_, count)| *count > 0).collect(),
            share: share(self.count, total).unwrap_or(0.0),
        }
    }
}

#[derive(Default)]
pub(super) struct Offender<'a> {
    pub(super) count: i64,
    /// Their last sanction, and the name written on it.
    last: Option<(NaiveDateTime, Option<&'a str>)>,
}

impl<'a> Offender<'a> {
    pub(super) fn shown(
        &self,
        user_id: &'a str,
        name: Option<&'a str>,
    ) -> ListedRepeatOffender<'a> {
        ListedRepeatOffender {
            user_id,
            name: name.or(self.last.and_then(|(_, tag)| tag)),
            count: self.count,
            last: self.last.map(|(at, _)| iso_date(&at)),
        }
    }
}

pub(super) struct Tally<'a> {
    /// The sanctions of each day, by the place of their kind.
    daily: [Vec<i64>; 7],
    pub(super) moderators: HashMap<&'a str, Moderator<'a>>,
    pub(super) offenders: HashMap<&'a str, Offender<'a>>,
    pub(super) given_at: HashMap<&'a str, NaiveDateTime>,
}

impl<'a> Tally<'a> {
    pub(super) fn of(sanctions: &'a [Given], start: NaiveDate, days: usize) -> Self {
        let mut tally = Self {
            daily: std::array::from_fn(|_| vec![0; days]),
            moderators: HashMap::new(),
            offenders: HashMap::new(),
            given_at: HashMap::with_capacity(sanctions.len()),
        };
        for (id, kind, target, target_tag, moderator, moderator_tag, at) in sanctions {
            let kind = place_of(kind);
            let day = usize::try_from(days_between(start, at.date()) - 1).ok();
            if let Some(point) = day.and_then(|day| tally.daily[kind].get_mut(day)) {
                *point += 1;
            }
            let of_moderator = tally
                .moderators
                .entry(moderator)
                .or_insert_with(|| Moderator {
                    tag: moderator_tag.as_deref(),
                    ..Default::default()
                });
            of_moderator.count += 1;
            of_moderator.kinds[kind] += 1;
            // The sanctions come from the oldest to the latest.
            let of_member = tally.offenders.entry(target).or_default();
            of_member.count += 1;
            of_member.last = Some((*at, target_tag.as_deref()));
            tally.given_at.insert(id, *at);
        }
        tally
    }

    /// The kinds given at least once.
    pub(super) fn series(&self) -> Vec<SanctionTypeTrend<'_>> {
        KINDS
            .into_iter()
            .zip(&self.daily)
            .filter_map(|(kind, values)| {
                let total: i64 = values.iter().sum();
                (total > 0).then_some(SanctionTypeTrend {
                    kind,
                    total,
                    values,
                })
            })
            .collect()
    }
}
