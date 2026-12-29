//! The layers of the planning, and what each of them says of itself.
use runique::chrono::TimeDelta;

/// What can be shown or hidden as a whole.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Layer {
    Meeting,
    Call,
    Absence,
    Task,
    Coverage,
    Voice,
    Reminder,
    ServerEvent,
    Giveaway,
    Tournament,
    Lottery,
    XpBoost,
    Schedule,
    TestingEnd,
    SanctionEnd,
}

pub struct About {
    /// Its name in the address and in the bot's answers.
    pub key: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    /// Its name in the list of layers.
    pub plural: &'static str,
}

impl Layer {
    pub const STAFF: [Self; 6] = [
        Self::Meeting,
        Self::Call,
        Self::Absence,
        Self::Task,
        Self::Coverage,
        Self::Voice,
    ];

    /// Those of the rest of the server, only read here.
    pub const SERVER: [Self; 9] = [
        Self::Reminder,
        Self::ServerEvent,
        Self::Giveaway,
        Self::Tournament,
        Self::Lottery,
        Self::XpBoost,
        Self::Schedule,
        Self::TestingEnd,
        Self::SanctionEnd,
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::STAFF.into_iter().chain(Self::SERVER)
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::all().find(|layer| layer.about().key == key)
    }

    pub fn about(self) -> About {
        let (key, icon, label, plural) = match self {
            Self::Meeting => (
                "meeting",
                "calendar",
                "planning_type_meeting",
                "planning_cal_meetings",
            ),
            Self::Call => (
                "call",
                "headphones",
                "planning_type_call",
                "planning_cal_calls",
            ),
            Self::Absence => (
                "absence",
                "sun",
                "planning_type_absence",
                "planning_cal_absences",
            ),
            Self::Task => (
                "task",
                "check-square",
                "planning_type_task",
                "planning_cal_tasks",
            ),
            Self::Coverage => (
                "coverage",
                "alert-triangle",
                "planning_type_coverage",
                "planning_cal_coverage",
            ),
            Self::Voice => ("voice", "mic", "planning_type_voice", "planning_cal_voice"),
            Self::Reminder => (
                "reminder",
                "bell",
                "planning_type_reminder",
                "planning_cal_reminders",
            ),
            Self::ServerEvent => (
                "server_event",
                "megaphone",
                "planning_type_server_event",
                "planning_cal_server_events",
            ),
            Self::Giveaway => (
                "giveaway",
                "gift",
                "planning_type_giveaway",
                "planning_cal_giveaways",
            ),
            Self::Tournament => (
                "tournament",
                "trophy",
                "planning_type_tournament",
                "planning_cal_tournaments",
            ),
            Self::Lottery => (
                "lottery",
                "ticket",
                "planning_type_lottery",
                "planning_cal_lotteries",
            ),
            Self::XpBoost => (
                "xp_boost",
                "zap",
                "planning_type_xp_boost",
                "planning_cal_xp_boosts",
            ),
            Self::Schedule => (
                "schedule",
                "send",
                "planning_type_schedule",
                "planning_cal_schedules",
            ),
            Self::TestingEnd => (
                "testing_end",
                "graduation-cap",
                "planning_type_testing_end",
                "planning_cal_testing_end",
            ),
            Self::SanctionEnd => (
                "sanction_end",
                "ban",
                "planning_type_sanction_end",
                "planning_cal_sanction_end",
            ),
        };
        About {
            key,
            icon,
            label,
            plural,
        }
    }

    /// The section whose rights open it; `None` for the settings' own.
    pub fn section(self) -> Option<&'static str> {
        match self {
            Self::ServerEvent => Some("events"),
            Self::Giveaway => Some("giveaways"),
            Self::Tournament => Some("tournaments"),
            Self::Lottery => Some("lottery"),
            Self::XpBoost => Some("leveling"),
            Self::TestingEnd => Some("tutoring"),
            Self::SanctionEnd => Some("sanctions"),
            _ => None,
        }
    }

    /// A moment rather than a while: its end is only there to draw it.
    pub fn is_instant(self) -> bool {
        matches!(
            self,
            Self::Task
                | Self::Reminder
                | Self::Giveaway
                | Self::Lottery
                | Self::Schedule
                | Self::TestingEnd
                | Self::SanctionEnd
        )
    }

    /// How long it is drawn when nothing says when it ends.
    pub(super) fn usual_length(self) -> TimeDelta {
        match self {
            Self::Meeting | Self::Task | Self::ServerEvent | Self::Tournament => {
                TimeDelta::hours(1)
            }
            _ => TimeDelta::minutes(30),
        }
    }
}
