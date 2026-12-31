//! The voices that say the codes: a recording by symbol and by language, in the program
//! itself. `clips/NOTICE.md` says where they come from.
// Bot: voiceCaptchaService.ts, `VOICE_ALPHABETS` and `loadPack`.
use runique::prelude::Duration;

use entities_protection::raid_protection_config::Model as Settings;

/// All that is said, in the order of the recordings below. O and 0 are told apart by ear.
pub const SYMBOLS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

#[derive(Clone, Copy)]
pub enum Voice {
    French,
    English,
}

impl Voice {
    /// The one of the server, French unless it asks for English.
    pub fn of(settings: &Settings) -> Self {
        let chosen = settings.captcha_voice_locale.as_str();
        if chosen.eq_ignore_ascii_case("EN") {
            Self::English
        } else {
            Self::French
        }
    }

    /// What says the whole code; `None` when one of its symbols has no recording.
    pub fn saying(self, code: &str) -> Option<Vec<&'static [u8]>> {
        let recordings = match self {
            Self::French => &FRENCH,
            Self::English => &ENGLISH,
        };
        let said = code.bytes().map(|symbol| {
            let symbol = symbol.to_ascii_uppercase();
            let place = SYMBOLS.iter().position(|known| *known == symbol)?;
            Some(recordings[place])
        });
        said.collect()
    }

    /// How long a symbol takes, near enough to announce a wait.
    pub fn time_of_symbol(self) -> Duration {
        match self {
            Self::French => Duration::from_millis(900),
            Self::English => Duration::from_millis(1000),
        }
    }
}

static FRENCH: [&[u8]; 36] = [
    include_bytes!("clips/fr/0-3.ogg"),
    include_bytes!("clips/fr/1-3.ogg"),
    include_bytes!("clips/fr/2-3.ogg"),
    include_bytes!("clips/fr/3-3.ogg"),
    include_bytes!("clips/fr/4-3.ogg"),
    include_bytes!("clips/fr/5-3.ogg"),
    include_bytes!("clips/fr/6-3.ogg"),
    include_bytes!("clips/fr/7-3.ogg"),
    include_bytes!("clips/fr/8-3.ogg"),
    include_bytes!("clips/fr/9-3.ogg"),
    include_bytes!("clips/fr/A-3.ogg"),
    include_bytes!("clips/fr/B-3.ogg"),
    include_bytes!("clips/fr/C-3.ogg"),
    include_bytes!("clips/fr/D-3.ogg"),
    include_bytes!("clips/fr/E-3.ogg"),
    include_bytes!("clips/fr/F-3.ogg"),
    include_bytes!("clips/fr/G-3.ogg"),
    include_bytes!("clips/fr/H-3.ogg"),
    include_bytes!("clips/fr/I-3.ogg"),
    include_bytes!("clips/fr/J-3.ogg"),
    include_bytes!("clips/fr/K-3.ogg"),
    include_bytes!("clips/fr/L-3.ogg"),
    include_bytes!("clips/fr/M-3.ogg"),
    include_bytes!("clips/fr/N-3.ogg"),
    include_bytes!("clips/fr/O-3.ogg"),
    include_bytes!("clips/fr/P-3.ogg"),
    include_bytes!("clips/fr/Q-3.ogg"),
    include_bytes!("clips/fr/R-3.ogg"),
    include_bytes!("clips/fr/S-3.ogg"),
    include_bytes!("clips/fr/T-3.ogg"),
    include_bytes!("clips/fr/U-3.ogg"),
    include_bytes!("clips/fr/V-3.ogg"),
    include_bytes!("clips/fr/W-3.ogg"),
    include_bytes!("clips/fr/X-3.ogg"),
    include_bytes!("clips/fr/Y-3.ogg"),
    include_bytes!("clips/fr/Z-3.ogg"),
];

static ENGLISH: [&[u8]; 36] = [
    include_bytes!("clips/en/0-3.ogg"),
    include_bytes!("clips/en/1-3.ogg"),
    include_bytes!("clips/en/2-3.ogg"),
    include_bytes!("clips/en/3-3.ogg"),
    include_bytes!("clips/en/4-3.ogg"),
    include_bytes!("clips/en/5-3.ogg"),
    include_bytes!("clips/en/6-3.ogg"),
    include_bytes!("clips/en/7-3.ogg"),
    include_bytes!("clips/en/8-3.ogg"),
    include_bytes!("clips/en/9-3.ogg"),
    include_bytes!("clips/en/A-3.ogg"),
    include_bytes!("clips/en/B-3.ogg"),
    include_bytes!("clips/en/C-3.ogg"),
    include_bytes!("clips/en/D-3.ogg"),
    include_bytes!("clips/en/E-3.ogg"),
    include_bytes!("clips/en/F-3.ogg"),
    include_bytes!("clips/en/G-3.ogg"),
    include_bytes!("clips/en/H-3.ogg"),
    include_bytes!("clips/en/I-3.ogg"),
    include_bytes!("clips/en/J-3.ogg"),
    include_bytes!("clips/en/K-3.ogg"),
    include_bytes!("clips/en/L-3.ogg"),
    include_bytes!("clips/en/M-3.ogg"),
    include_bytes!("clips/en/N-3.ogg"),
    include_bytes!("clips/en/O-3.ogg"),
    include_bytes!("clips/en/P-3.ogg"),
    include_bytes!("clips/en/Q-3.ogg"),
    include_bytes!("clips/en/R-3.ogg"),
    include_bytes!("clips/en/S-3.ogg"),
    include_bytes!("clips/en/T-3.ogg"),
    include_bytes!("clips/en/U-3.ogg"),
    include_bytes!("clips/en/V-3.ogg"),
    include_bytes!("clips/en/W-3.ogg"),
    include_bytes!("clips/en/X-3.ogg"),
    include_bytes!("clips/en/Y-3.ogg"),
    include_bytes!("clips/en/Z-3.ogg"),
];
