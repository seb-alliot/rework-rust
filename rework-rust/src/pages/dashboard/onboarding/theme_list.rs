//! What a server is for, and the sections of the server template it keeps.
use runique::prelude::*;

/// For `mapping.js`.
#[derive(Serialize)]
pub struct ThemeSections {
    key: &'static str,
    sections: &'static [&'static str],
}

const EVERYTHING_BUT_BOTS: &[&str] = &[
    "access", "security", "staff", "tickets", "welcome", "stats", "text", "fun", "voice",
];

pub const SECTIONS: &[ThemeSections] = &[
    ThemeSections {
        key: "communaute",
        sections: EVERYTHING_BUT_BOTS,
    },
    ThemeSections {
        key: "gaming",
        sections: &[
            "access", "security", "staff", "tickets", "welcome", "stats", "text", "fun", "bots",
            "voice",
        ],
    },
    ThemeSections {
        key: "entraide",
        sections: &["access", "security", "staff", "tickets", "welcome", "text"],
    },
    ThemeSections {
        key: "creation",
        sections: EVERYTHING_BUT_BOTS,
    },
];
