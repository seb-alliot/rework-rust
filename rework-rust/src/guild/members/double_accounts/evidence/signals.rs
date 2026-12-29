//! What makes an account look like another's second one: each signal, and the family it
//! belongs to.
// Bot: dc/types.ts.
use runique::prelude::*;

/// Signals of one family say much the same thing; those of several confirm each other.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Family {
    Identity,
    Temporal,
    Network,
    Behavioral,
    Technical,
    Moderation,
    Voice,
}

pub(super) const FAMILY_COUNT: f64 = 7.0;

/// Every signal the bot raises, those only raised on arrival included: the decisions of
/// the staff it learns from hold them all.
pub(super) const KINDS: [(&str, Family); 33] = [
    ("username_similarity", Family::Identity),
    ("username_numeric_suffix", Family::Identity),
    ("shared_avatar", Family::Identity),
    ("no_profile_picture", Family::Identity),
    ("role_pattern", Family::Identity),
    ("young_account", Family::Temporal),
    ("creation_proximity", Family::Temporal),
    ("join_proximity", Family::Temporal),
    ("sequential_ids", Family::Temporal),
    ("invite_link", Family::Network),
    ("invite_loop", Family::Network),
    ("inviter_is_suspected_dc", Family::Network),
    ("same_inviter_multiple", Family::Network),
    ("mention_network", Family::Network),
    ("never_interact", Family::Network),
    ("stylometry_match", Family::Behavioral),
    ("ngram_match", Family::Behavioral),
    ("activity_heatmap", Family::Behavioral),
    ("temporal_exclusivity", Family::Behavioral),
    ("cadence_match", Family::Behavioral),
    ("daily_pattern", Family::Behavioral),
    ("shared_locale", Family::Behavioral),
    ("low_activity_pair", Family::Behavioral),
    ("shared_ip", Family::Technical),
    ("ip_subnet", Family::Technical),
    ("device_fingerprint", Family::Technical),
    ("oauth_connections", Family::Technical),
    ("cross_server_alt", Family::Technical),
    ("banned_alt", Family::Moderation),
    ("repeat_rejoiner", Family::Moderation),
    ("shared_sanction_history", Family::Moderation),
    ("cross_server_link", Family::Moderation),
    ("voice_alternation", Family::Voice),
];

pub(super) fn family_of(kind: &str) -> Option<Family> {
    let known = KINDS.iter().find(|(known, _)| *known == kind);
    known.map(|(_, family)| *family)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Signal {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub label: String,
    /// How sure it is by itself, out of 100.
    pub score: i64,
    /// The other account, when it names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The signals raised about a member, and the accounts they name, each once.
#[derive(Default)]
pub(super) struct Raised {
    pub signals: Vec<Signal>,
    pub alts: Vec<String>,
}

impl Raised {
    pub fn add(&mut self, signal: Signal) {
        if let Some(other) = &signal.matched_user_id
            && !self.names(other)
        {
            self.alts.push(other.clone());
        }
        self.signals.push(signal);
    }

    pub fn names(&self, other: &str) -> bool {
        self.alts.iter().any(|alt| alt == other)
    }

    /// A bot is nobody's second account: `Link the accounts` would link the member to it.
    pub fn without(&mut self, bots: &HashSet<String>) {
        self.alts.retain(|alt| !bots.contains(alt));
        self.signals.retain(|signal| {
            let other = signal.matched_user_id.as_ref();
            other.is_none_or(|other| !bots.contains(other))
        });
    }
}
