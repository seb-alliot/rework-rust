//! Where a suggestion stands: waiting, or what the staff made of it.

/// The color of a suggestion that waits, and of what invites to make one.
pub const WAITING_COLOR: u32 = 0xfe75c2;

/// As the database names them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Pending,
    Approved,
    /// Accepted, and being made.
    InProgress,
    Rejected,
    Implemented,
}

/// What becomes of the author's reward when the status changes.
pub(crate) enum RewardMove {
    Give,
    TakeBack,
}

impl Status {
    const ALL: [Self; 5] = [
        Self::Pending,
        Self::Approved,
        Self::InProgress,
        Self::Rejected,
        Self::Implemented,
    ];

    pub(crate) fn sent(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    /// An old row may have a status nobody knows: it waits.
    pub(crate) fn saved(name: &str) -> Self {
        Self::sent(name).unwrap_or(Self::Pending)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::InProgress => "IN_PROGRESS",
            Self::Rejected => "REJECTED",
            Self::Implemented => "IMPLEMENTED",
        }
    }

    /// The end of the keys of its texts.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::InProgress => "in_progress",
            Self::Rejected => "rejected",
            Self::Implemented => "implemented",
        }
    }

    pub(crate) fn color(self) -> u32 {
        match self {
            Self::Pending => WAITING_COLOR,
            Self::Approved => 0x57f287,
            Self::InProgress => 0xfee75c,
            Self::Rejected => 0xed4245,
            Self::Implemented => 0x5865f2,
        }
    }

    /// Whether the members still vote: while it waits, and until it is made when the
    /// server wants to know how much it is wished for.
    pub(crate) fn takes_votes(self, while_approved: bool) -> bool {
        match self {
            Self::Pending => true,
            Self::Approved | Self::InProgress => while_approved,
            Self::Rejected | Self::Implemented => false,
        }
    }

    fn is_accepted(self) -> bool {
        matches!(self, Self::Approved | Self::InProgress | Self::Implemented)
    }

    /// Given once when the suggestion is accepted, taken back when it no longer is.
    pub(crate) fn reward_after(self, after: Self) -> Option<RewardMove> {
        match (self.is_accepted(), after.is_accepted()) {
            (false, true) => Some(RewardMove::Give),
            (true, false) => Some(RewardMove::TakeBack),
            _ => None,
        }
    }
}
