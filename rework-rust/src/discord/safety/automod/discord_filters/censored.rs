//! What to hide in a message Discord blocked, when the rule is one of Kotbo's own and the
//! server chose to censor.
// Bot: autoModService.ts, `censorRangesForRule`.
use runique::prelude::{LazyLock, Regex};

use super::{
    keywords::Words,
    masks::{Kind, Span},
};
use crate::native_rules::filters::{
    ALL_LINKS, HARMLESS_LINKS, INVITATION_LINKS, INVITATIONS, LINKS, MOST_ALLOWED, PROFANITY, WORDS,
};
use entities_protection::auto_mod_config::Model as Filters;

const CENSOR: &str = "CENSOR";

static INVITATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)discord(?:app)?\.(?:gg|com/invite)/").expect("the pattern is valid")
});

pub struct Censored {
    pub spans: Vec<Span>,
    /// What the passage Discord tells of is.
    pub kind_of: fn(&str) -> Kind,
    /// The name of the text that says what is refused.
    pub rule: &'static str,
}

/// `None` for a rule that only blocks.
pub fn by_rule(rule_name: &str, filters: &Filters, content: &str) -> Option<Censored> {
    let is = |name: &str, action: &str| rule_name == name && action == CENSOR;
    if is(WORDS.name, &filters.custom_words_action) {
        let words = Words::of(filters.custom_words.iter().flatten());
        let allowed = Words::of(filters.custom_words_allow_list.iter().flatten());
        return Some(Censored {
            spans: words.spans_in(content, &allowed, Kind::Word),
            kind_of: |_| Kind::Word,
            rule: "y2_am_rule_word",
        });
    }
    if is(PROFANITY.name, &filters.profanity_action) {
        // The lists of Discord aren't public: only the passage it tells of is known.
        return Some(Censored {
            spans: Vec::new(),
            kind_of: |_| Kind::Word,
            rule: "y2_am_rule_profanity",
        });
    }
    let invitations = Words::of(INVITATION_LINKS);
    if is(INVITATIONS.name, &filters.invite_filter_action) {
        let codes = filters.invite_filter_allowed_guilds.iter().flatten();
        let codes = codes
            .map(|code| code.trim())
            .filter(|code| !code.is_empty());
        let allowed = codes.map(|code| format!("*discord.gg/{code}*"));
        let allowed = Words::of(allowed.take(MOST_ALLOWED));
        return Some(Censored {
            spans: invitations.spans_in(content, &allowed, Kind::Invitation),
            kind_of: kind_of_link,
            rule: "y2_am_rule_invite",
        });
    }
    if is(LINKS.name, &filters.links_action) {
        let harmless = HARMLESS_LINKS.iter().filter(|_| filters.links_level == 1);
        let own = filters.links_whitelist.iter().flatten();
        let allowed = harmless
            .map(ToString::to_string)
            .chain(own.map(|site| format!("*{site}*")));
        let allowed = Words::of(allowed.take(MOST_ALLOWED));
        let mut spans = invitations.spans_in(content, &allowed, Kind::Invitation);
        if filters.links_level != 0 {
            spans.extend(Words::of(ALL_LINKS).spans_in(content, &allowed, Kind::Link));
        }
        return Some(Censored {
            spans,
            kind_of: kind_of_link,
            rule: "y2_am_rule_link",
        });
    }
    None
}

/// An invitation is told by what it says, whichever rule stopped it.
fn kind_of_link(passage: &str) -> Kind {
    if INVITATION.is_match(passage) {
        Kind::Invitation
    } else {
        Kind::Link
    }
}
