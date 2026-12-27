//! The members, the roles and the invitations in rankings.
use super::{
    Badge,
    bot_answers::{Active, Age, Link, Moderator, Sanctioned, Source, Staff, Tag, Toxic},
    how_long_they_stay::retention,
};
use administration_frame::figures::{Ranked, voice};
use base_writing::format::is_discord_id;
use tools::writing::translated_texts::{number, text, text_with};

pub(super) fn age(age: &Age) -> Ranked {
    let label = match age.key.as_str() {
        "under1d" => text("cns_age_under_1d"),
        "under7d" => text("cns_age_under_7d"),
        "under30d" => text("cns_age_under_30d"),
        "under365d" => text("cns_age_under_365d"),
        "over365d" => text("cns_age_over_365d"),
        other => other.to_string(),
    };
    Ranked::new(label, age.count)
}

pub(super) fn sheet_of(guild_id: &str) -> Option<String> {
    is_discord_id(guild_id).then(|| format!("{}/{guild_id}", crate::server_sheet::PARENT))
}

pub(super) fn worn_tag(tag: Tag) -> Ranked {
    let href = sheet_of(&tag.guild_id);
    let ranked = Ranked::new(tag.name.unwrap_or(tag.guild_id), tag.count)
        .said_beside(tag.tag.unwrap_or_default())
        .image(tag.icon_url.as_deref());
    match href {
        Some(href) => ranked.leading_to(href),
        None => ranked,
    }
}

pub(super) fn active(member: Active) -> Ranked {
    let mut about = text_with("cns_in_voice", &[("time", &voice(member.voice_minutes))]);
    if member.staff {
        about.push_str(" · ");
        about.push_str(&text("cns_staff"));
    }
    Ranked::new(member.name, member.messages)
        .said_beside(about)
        .image(member.avatar_url.as_deref())
}

pub(super) fn badges(staff: &Staff) -> Vec<Badge> {
    let badge = |name: &str, count: i64, tone: &'static str| Badge {
        label: text_with(name, &[("n", &number(count))]),
        tone,
    };
    let mut badges = vec![
        badge("cns_staff_declared", staff.declared, "neutral"),
        badge("cns_staff_acting", staff.acting, "primary"),
    ];
    if staff.idle_declared > 0 {
        badges.push(badge("cns_staff_idle", staff.idle_declared, "warning"));
    }
    badges
}

pub(super) fn moderator(member: Moderator) -> Ranked {
    let about = if member.declared {
        "cns_moderator_declared"
    } else {
        "cns_moderator_undeclared"
    };
    Ranked::new(member.name, member.sanctions)
        .said_beside(text(about))
        .image(member.avatar_url.as_deref())
}

pub(super) fn sanctioned(member: Sanctioned) -> Ranked {
    Ranked::new(member.name, member.count)
        .said_beside(text("cns_risk_sanctions"))
        .image(member.avatar_url.as_deref())
}

pub(super) fn toxic(member: Toxic) -> Ranked {
    let analyzed = number(member.analyzed);
    Ranked::new(member.name, member.toxic)
        .said_beside(text_with("cns_risk_analyzed", &[("n", &analyzed)]))
        .image(member.avatar_url.as_deref())
}

pub(super) fn source(source: &Source) -> Ranked {
    let label = match source.kind.as_str() {
        "invite" => text("cns_source_invite"),
        "vanity" => text("cns_source_vanity"),
        "label" => text("cns_source_label"),
        "unknown" => text("cns_source_unknown"),
        other => other.to_string(),
    };
    Ranked::new(label, source.joined).said_beside(retention(source.retention))
}

pub(super) fn link(link: Link) -> Ranked {
    let mut about = retention(link.retention);
    if link.is_vanity {
        about.push_str(" · ");
        about.push_str(&text("cns_link_vanity"));
    }
    Ranked::new(link.label.unwrap_or(link.code), link.joined).said_beside(about)
}
