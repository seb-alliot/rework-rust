//! How far back the ranking of the members goes.
use tools::{figures::measures::PageTab, writing::translated_texts::text};

/// What the points are counted over.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Period {
    Week,
    Month,
    All,
}

impl Period {
    const ALL: [Self; 3] = [Self::Week, Self::Month, Self::All];

    /// Any other name is all of it, as for the bot.
    pub(super) fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|period| Some(period.code()) == name)
            .unwrap_or(Self::All)
    }

    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    /// Nothing for the usual one.
    pub(super) fn in_address(self) -> &'static str {
        if self == Self::All { "" } else { self.code() }
    }

    /// The links that change it, `to` being given what the address holds.
    pub(super) fn links(shown: Self, to: impl Fn(&str) -> String) -> Vec<PageTab> {
        Self::ALL
            .into_iter()
            .map(|period| PageTab {
                label: text(match period {
                    Self::Week => "rep_period_week",
                    Self::Month => "rep_period_month",
                    Self::All => "rep_period_all",
                }),
                icon: "",
                href: to(period.in_address()),
                active: period == shown,
            })
            .collect()
    }
}
