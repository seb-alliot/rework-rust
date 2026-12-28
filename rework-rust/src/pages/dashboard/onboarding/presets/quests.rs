//! The quests the step `animation` offers: ordinary things to do, that come back.
use crate::server_language::ServerLanguage;

const DAY: i32 = 24;
const WEEK: i32 = 7 * DAY;

pub struct Quest {
    pub key: &'static str,
    /// Of its texts, `bot_quest_<name>`.
    name: &'static str,
    pub emoji: &'static str,
    pub objective: &'static str,
    pub target: i32,
    pub window_hours: i32,
    pub coins: i32,
    pub xp: i32,
    pub is_usual: bool,
}

pub static QUESTS: [Quest; 5] = [
    Quest {
        key: "daily-messages",
        name: "messages",
        emoji: "💬",
        objective: "SEND_MESSAGES",
        target: 15,
        window_hours: DAY,
        coins: 60,
        xp: 100,
        is_usual: true,
    },
    Quest {
        key: "daily-voice",
        name: "voice",
        emoji: "🎧",
        objective: "VOICE_MINUTES",
        target: 20,
        window_hours: DAY,
        coins: 80,
        xp: 150,
        is_usual: true,
    },
    Quest {
        key: "daily-react",
        name: "react",
        emoji: "👍",
        objective: "REACT_MESSAGES",
        target: 10,
        window_hours: DAY,
        coins: 30,
        xp: 50,
        is_usual: true,
    },
    Quest {
        key: "daily-reply",
        name: "reply",
        emoji: "↩️",
        objective: "REPLY_MESSAGES",
        target: 5,
        window_hours: DAY,
        coins: 40,
        xp: 70,
        is_usual: false,
    },
    Quest {
        key: "weekly-threads",
        name: "threads",
        emoji: "🧵",
        objective: "CREATE_THREADS",
        target: 3,
        window_hours: WEEK,
        coins: 250,
        xp: 500,
        is_usual: false,
    },
];

impl Quest {
    pub fn is_daily(&self) -> bool {
        self.window_hours == DAY
    }

    /// Its name and its description: what the members will read.
    pub fn written(&self, language: ServerLanguage) -> (String, String) {
        let name = format!("bot_quest_{}", self.name);
        (language.text(&name), language.text(&format!("{name}_desc")))
    }
}
