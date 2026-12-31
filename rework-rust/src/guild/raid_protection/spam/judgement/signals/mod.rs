//! What makes a message look like spam. Each signal is looked for alone, always in the same
//! order.
// Bot: spam/signals.ts, `collectSignals`.
mod automation;
mod content;
mod spread;

use std::fmt::Display;

use super::{Judged, Written, likeness::Compared};
use guild_moderation::bot_texts::said;

/// What a signal is about.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// How the message was made.
    Automation,
    /// Where it went.
    Diffusion,
    /// How many times.
    Repetition,
    /// What it says.
    Content,
    /// Who says it, and since when.
    Context,
}

impl Family {
    /// As written in the samples.
    pub fn name(self) -> &'static str {
        match self {
            Self::Automation => "AUTOMATION",
            Self::Diffusion => "DIFFUSION",
            Self::Repetition => "REPETITION",
            Self::Content => "CONTENT",
            Self::Context => "CONTEXT",
        }
    }

    /// Whether it counts less from a member who is believed.
    pub fn follows_trust(self) -> bool {
        matches!(self, Self::Content | Self::Context)
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    NoTyping,
    PasteBurst,
    InhumanRate,
    RegularIntervals,
    CrossChannelBurst,
    AttachmentFlood,
    NearDuplicate,
    RepeatIdentical,
    MentionBurst,
    EveryoneAttempt,
    UnicodeObfuscation,
    InviteLink,
    FirstMessageLink,
    LinkFromNewcomer,
}

impl Kind {
    /// Its name in the weights and the samples, what its texts start with, its family.
    fn described(self) -> (&'static str, &'static str, Family) {
        use Family::{Automation, Content, Context, Diffusion, Repetition};

        match self {
            Self::NoTyping => ("no_typing", "no_typing", Automation),
            Self::PasteBurst => ("paste_burst", "paste", Automation),
            Self::InhumanRate => ("inhuman_rate", "rate", Automation),
            Self::RegularIntervals => ("regular_intervals", "intervals", Automation),
            Self::CrossChannelBurst => ("cross_channel_burst", "cross", Diffusion),
            Self::AttachmentFlood => ("attachment_flood", "attach", Diffusion),
            Self::NearDuplicate => ("near_duplicate", "near", Repetition),
            Self::RepeatIdentical => ("repeat_identical", "identical", Repetition),
            Self::MentionBurst => ("mention_burst", "mention", Content),
            Self::EveryoneAttempt => ("everyone_attempt", "everyone", Content),
            Self::UnicodeObfuscation => ("unicode_obfuscation", "obfus", Content),
            Self::InviteLink => ("invite_link", "invite", Content),
            Self::FirstMessageLink => ("first_message_link", "firstlink", Context),
            Self::LinkFromNewcomer => ("link_from_newcomer", "newcomer", Context),
        }
    }

    pub fn name(self) -> &'static str {
        self.described().0
    }

    pub fn family(self) -> Family {
        self.described().2
    }
}

pub struct Signal {
    pub kind: Kind,
    /// How sure it is by itself, from 0 to 100.
    pub score: i32,
    pub label: String,
    pub detail: Option<String>,
}

/// What the signals are looked for in.
struct Searched<'a> {
    judged: &'a Judged<'a>,
    /// The messages the server looks back at, each with how much it looks like this one.
    lately: Vec<(&'a Written, f64)>,
}

impl<'a> Searched<'a> {
    fn new(judged: &'a Judged<'a>) -> Self {
        let settings = judged.settings;
        let since = judged.message.at - i64::from(settings.window_seconds) * 1000;
        let messages = judged.before.messages.iter().map(|sent| &**sent);
        let messages = messages.filter(|message| message.at >= since);
        let is_compared = settings.cross_channel_enabled || settings.duplicate_enabled;
        let own = is_compared.then(|| Compared::new(&judged.message.normal_form));
        let likeness_of = |message: &Written| {
            own.as_ref()
                .map_or(0.0, |own| own.likeness(&message.normal_form))
        };
        let lately = messages.map(|message| (message, likeness_of(message)));
        Self {
            judged,
            lately: lately.collect(),
        }
    }

    fn signal(&self, kind: Kind, score: i32, detail: Option<String>) -> Signal {
        let (_, text, _) = kind.described();
        Signal {
            kind,
            score,
            label: said(self.judged.lang, &format!("x8_spam_{text}_label"), &[]),
            detail,
        }
    }

    /// The same, detailed with `values`.
    fn detailed(&self, kind: Kind, score: i32, values: &[(&str, &dyn Display)]) -> Signal {
        let (_, text, _) = kind.described();
        let values: Vec<(&str, String)> = values
            .iter()
            .map(|(name, value)| (*name, value.to_string()))
            .collect();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let detail = said(self.judged.lang, &format!("x8_spam_{text}_detail"), &values);
        self.signal(kind, score, Some(detail))
    }
}

pub(super) fn found_in(judged: &Judged<'_>) -> Vec<Signal> {
    let searched = Searched::new(judged);
    let found = [
        automation::no_typing(&searched),
        automation::paste_burst(&searched),
        automation::inhuman_rate(&searched),
        automation::regular_intervals(&searched),
        spread::cross_channel_burst(&searched),
        spread::near_duplicate(&searched),
        spread::attachment_flood(&searched),
        content::mention_burst(&searched),
        content::everyone_attempt(&searched),
        content::unicode_obfuscation(&searched),
        content::invite_link(&searched),
        content::first_message_link(&searched),
        content::link_from_newcomer(&searched),
    ];
    found.into_iter().flatten().collect()
}
