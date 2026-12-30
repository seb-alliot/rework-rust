//! The journals of the moderation, all of the same shape: who, by whom, and why.
use runique::{prelude::*, translation::Lang};
use twilight_model::{
    guild::audit_log::{AuditLogChange, AuditLogEntry, AuditLogEventType},
    util::Timestamp,
};

use crate::{
    journal::{self, Entry, Who},
    messages::case_button,
    structure::deadline,
};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use base_writing::format::iso_date;
use discord_shared::language::said;

pub(super) enum Act {
    Kick,
    Ban,
    Unban,
    /// Whether the microphone, then the headset, are now off; `None` for the one that
    /// didn't change.
    Voice(Option<bool>, Option<bool>),
    /// Until when they were silenced, and until when they are.
    Silence(Option<Timestamp>, Option<Timestamp>),
}

impl Act {
    /// Nothing for a member changed in another way: a nickname, say.
    pub(super) fn all_of(entry: &AuditLogEntry) -> Vec<Self> {
        match entry.action_type {
            AuditLogEventType::MemberKick => vec![Self::Kick],
            AuditLogEventType::MemberBanAdd => vec![Self::Ban],
            AuditLogEventType::MemberBanRemove => vec![Self::Unban],
            AuditLogEventType::MemberUpdate => changes_of(&entry.changes),
            _ => Vec::new(),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Kick => "moderation_kick",
            Self::Ban => "moderation_ban",
            Self::Unban => "moderation_unban",
            Self::Voice(..) => "voice_moderation",
            Self::Silence(..) => "moderation_timeout",
        }
    }

    fn color(&self) -> u32 {
        match self {
            Self::Kick => 0xf7_7f00,
            Self::Ban => 0xd6_2828,
            Self::Unban => 0x2a_9d8f,
            Self::Voice(..) => 0x45_7b9d,
            Self::Silence(..) => 0xe9_c46a,
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::Kick => "kick_title",
            Self::Ban => "ban_title",
            Self::Unban => "unban_title",
            Self::Voice(..) => "voice_mod_title",
            Self::Silence(old, Some(new)) if is_to_come(*new) => match old {
                Some(_) => "timeout_updated",
                None => "timeout_applied",
            },
            Self::Silence(..) => "timeout_removed",
        }
    }

    /// What it says beside who, by whom and why.
    fn fields(&self, lang: Lang) -> Vec<(String, String, bool)> {
        let field = |name: &str, value: String| (text(lang, name), value, true);
        match *self {
            Self::Kick | Self::Ban | Self::Unban => Vec::new(),
            Self::Voice(muted, deafened) => {
                let shown =
                    |is_off: bool, off: &str, on: &str| text(lang, if is_off { off } else { on });
                let muted = muted.map(|is_off| shown(is_off, "mic_muted", "mic_restored"));
                let deafened = deafened.map(|is_off| shown(is_off, "deafened", "undeafened"));
                let muted = muted.map(|value| field("mic", value));
                let deafened = deafened.map(|value| field("headset", value));
                muted.into_iter().chain(deafened).collect()
            }
            Self::Silence(old, new) => vec![
                field("old_deadline", deadline(lang, old)),
                field("new_deadline", deadline(lang, new)),
            ],
        }
    }
}

fn changes_of(changes: &[AuditLogChange]) -> Vec<Act> {
    let (mut muted, mut deafened, mut silenced) = (None, None, None);
    for change in changes {
        match change {
            AuditLogChange::Mute { new, .. } => muted = Some(new.unwrap_or_default()),
            AuditLogChange::Deaf { new, .. } => deafened = Some(new.unwrap_or_default()),
            AuditLogChange::CommunicationDisabledUntil { new, old } => {
                silenced = Some(Act::Silence(*old, *new));
            }
            _ => {}
        }
    }
    let voice = (muted.is_some() || deafened.is_some()).then_some(Act::Voice(muted, deafened));
    voice.into_iter().chain(silenced).collect()
}

fn is_to_come(until: Timestamp) -> bool {
    until.as_micros() > now().and_utc().timestamp_micros()
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}

/// What the journals of an entry have in common.
pub(super) struct Told<'a> {
    pub guild: u64,
    pub lang: Lang,
    pub target: (u64, Who),
    pub by: (u64, Who),
    /// Empty when none was given.
    pub reason: &'a str,
}

impl Told<'_> {
    pub(super) async fn send(&self, db: &ADb, act: Act) {
        let lang = self.lang;
        let ((target_id, target), (by_id, by)) = (&self.target, &self.by);
        let reason = if self.reason.is_empty() {
            text(lang, "no_reason")
        } else {
            self.reason.to_string()
        };
        let mut fields = vec![
            (text(lang, "target_member"), target.named(), true),
            (text(lang, "moderator"), by.named(), true),
            (text(lang, "reason"), reason, false),
        ];
        fields.extend(act.fields(lang));

        let mut buttons = vec![case_button(*target_id, lang).await];
        // Discord refuses the same button twice, and a moderator may mute themselves.
        if by_id != target_id {
            buttons.push(case_button(*by_id, lang).await);
        }
        let entry = Entry {
            guild: self.guild,
            channel: None,
            kind: act.kind(),
            embed: Embed {
                title: text(lang, act.title()),
                color: act.color(),
                fields,
                timestamp: iso_date(&now()),
                ..Embed::default()
            },
            by: Some(by.clone()),
            buttons,
            files: Vec::new(),
        };
        journal::tell(db, lang, entry).await;
    }
}
