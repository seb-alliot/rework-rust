//! Texts written by a server, made fit for a menu or a button (`optionDescription` and
//! `optionEmoji` of `rpgPanelService.ts`). Discord refuses a whole message for one empty
//! description, or one emoji that isn't one.
use runique::prelude::{LazyLock, Regex};

use base_discord::server_content::emojis::PartialEmoji;
use base_writing::sent_values::{cut_text, length};

const LONGEST_DESCRIPTION: usize = 100;
const CUT: &str = "...";

static SERVER_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^<a?:[0-9A-Za-z_]{2,32}:[0-9]{17,20}>$").expect("the pattern is valid")
});
static PICTOGRAM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Extended_Pictographic}").expect("the pattern is valid"));

pub trait GameText {
    fn written(&self) -> &str;

    /// The text, ended by dots when it is longer than `longest`.
    fn shortened(&self, longest: usize) -> String {
        let text = self.written();
        if length(text) <= longest {
            return text.to_string();
        }
        let kept = cut_text(text, longest.saturating_sub(CUT.len()));
        format!("{kept}{CUT}")
    }

    /// Under a choice of a menu, `None` when there is nothing to say.
    fn as_description(&self) -> Option<String> {
        let text = self.written().trim();
        (!text.is_empty()).then(|| text.shortened(LONGEST_DESCRIPTION))
    }

    /// Beside a choice or on a button, `None` for what isn't an emoji.
    fn as_emoji(&self) -> Option<PartialEmoji> {
        let text = self.written().trim();
        if SERVER_EMOJI.is_match(text) || PICTOGRAM.is_match(text) {
            PartialEmoji::written(text)
        } else {
            None
        }
    }
}

impl GameText for str {
    fn written(&self) -> &str {
        self
    }
}
