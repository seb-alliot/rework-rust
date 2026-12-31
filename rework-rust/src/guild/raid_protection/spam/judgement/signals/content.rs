//! What the message says, and who says it.
use runique::prelude::{LazyLock, Regex};

use super::{Kind, Searched, Signal};
use crate::spam::judgement::normal_form::{
    disguise_of, has_invitation, has_link, has_several_links, is_only_a_gif,
};
use guild_moderation::bot_texts::said;

const DAY: i64 = 24 * 60 * 60 * 1000;
/// Past this many messages, an invitation says nothing any more.
const INVITES_FREELY_AFTER: i32 = 50;

/// `\b` as JavaScript reads it: `@everyoné` names everyone.
static EVERYONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u:@(?:everyone|here)\b)").expect("the pattern is valid"));

pub(super) fn mention_burst(searched: &Searched<'_>) -> Option<Signal> {
    let count = searched.judged.mentions;
    if !searched.judged.settings.content_enabled || count < 5 {
        return None;
    }
    let score = if count >= 10 { 45 } else { 26 };
    Some(searched.detailed(Kind::MentionBurst, score, &[("count", &count)]))
}

/// `@everyone` written without the right to notify them.
pub(super) fn everyone_attempt(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let is_tried = judged.settings.content_enabled
        && !judged.notifies_everyone
        && EVERYONE.is_match(judged.content);
    is_tried.then(|| searched.signal(Kind::EveryoneAttempt, 28, None))
}

pub(super) fn unicode_obfuscation(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    if !judged.settings.content_enabled {
        return None;
    }
    let why = disguise_of(judged.content, judged.lang)?;
    Some(searched.signal(Kind::UnicodeObfuscation, 32, Some(why)))
}

/// An invitation from somebody who hardly ever spoke.
pub(super) fn invite_link(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let count = judged.trust.message_count;
    if !judged.settings.content_enabled
        || count > INVITES_FREELY_AFTER
        || !has_invitation(judged.content)
    {
        return None;
    }
    Some(searched.detailed(Kind::InviteLink, 26, &[("count", &count)]))
}

fn links_somewhere(content: &str) -> bool {
    has_link(content) && !is_only_a_gif(content)
}

/// A link in the very first messages of a member.
pub(super) fn first_message_link(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let count = judged.trust.message_count;
    if count > 2 || !links_somewhere(judged.content) {
        return None;
    }
    let score = if has_several_links(judged.content) {
        42
    } else {
        34
    };
    let number = count + 1;
    Some(searched.detailed(Kind::FirstMessageLink, score, &[("number", &number)]))
}

/// A link from somebody who came less than a day ago, worse with an account made this week.
pub(super) fn link_from_newcomer(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let trust = judged.trust;
    if trust.member_for? > DAY || !links_somewhere(judged.content) {
        return None;
    }
    let is_new_account = trust.account_age.is_some_and(|age| age < 7 * DAY);
    let (score, detail) = if is_new_account {
        (38, "x8_spam_newcomer_detail_young")
    } else {
        (24, "x8_spam_newcomer_detail")
    };
    let more = if has_several_links(judged.content) {
        8
    } else {
        0
    };
    let detail = said(judged.lang, detail, &[]);
    Some(searched.signal(Kind::LinkFromNewcomer, score + more, Some(detail)))
}
