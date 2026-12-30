//! How a new channel is named.
use runique::translation::Lang;

use crate::texts::said;
use base_writing::sent_values::cut_text;
use guild_channels::management::temp_voice_policy::USUAL_NAME;

const LONGEST_NAME: usize = 100;
const OWNER: &str = "{user}";

/// The name of the channel `owner` opens. A template nobody changed follows the language
/// of the server: the one saved is in that of whoever opened the page.
pub fn channel_name(template: &str, owner: &str, lang: Lang) -> String {
    let usual = |lang| said(lang, "setup_template_voice_name");
    let written = template.trim();
    let is_usual = written.is_empty()
        || written == USUAL_NAME
        || [Lang::Fr, Lang::En]
            .map(usual)
            .iter()
            .any(|one| one == written);
    let name = if is_usual {
        usual(lang).replace(OWNER, owner)
    } else {
        written.replace(OWNER, owner)
    };
    // `{user}` alone, for who has an empty name: Discord takes no channel without one.
    let name = if name.trim().is_empty() {
        USUAL_NAME.replace(OWNER, owner)
    } else {
        name
    };
    cut_text(name.trim(), LONGEST_NAME).to_string()
}
