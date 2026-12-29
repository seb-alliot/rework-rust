//! The role as `components/role_sheet/overview.html` takes it.
use runique::chrono::Datelike;
use runique::chrono_tz::Tz;
use runique::{prelude::*, translation::current_lang};

use super::{
    LOGS, MEMBERS, ROLES_PAGE,
    role_card::{Holder, NEUTRAL_COLOR, RoleCard},
};
use dashboard_frame::{
    people::{
        identity_card::{CardFact, Picture},
        shown_members::{MemberFiles, ShownMember},
    },
    visit::member_visit::Visit,
};
use tools::{
    page::page_links::{link_to, query_of},
    writing::{
        clock::month_and_year,
        local_dates::{LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

const MOST_PICTURES: usize = 4;
/// In place of what isn't known.
const UNKNOWN: &str = "—";

/// Of `role_rail`.
#[derive(Serialize)]
pub(super) struct Rail {
    pub(super) name: String,
    color: String,
    pictures: Vec<Picture>,
    facts: Vec<CardFact>,
    /// The journal kept to this role, empty for who can't open it.
    actions_href: String,
    page_href: String,
}

/// Of `role_summary`.
#[derive(Serialize)]
pub(super) struct Summary {
    members_title: String,
    members: Vec<ShownMember>,
    /// How many hold it besides, or empty.
    more: String,
    entries: Vec<ShownEntry>,
}

#[derive(Serialize)]
struct ShownEntry {
    when: LocalDate,
    said: String,
    href: String,
}

/// Of `role_permissions`.
#[derive(Serialize)]
pub(super) struct ShownPermission {
    label: String,
    is_granted: bool,
    has_changed: bool,
}

/// What the sheet of a role is made from.
pub(super) struct Opened<'a> {
    pub(super) visit: &'a Visit,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
    /// Whether the member may open the page of the logs.
    pub(super) opens_logs: bool,
}

impl Opened<'_> {
    pub(super) fn rail(&self, card: &RoleCard) -> Rail {
        let yes_or_no = |is_on| text(if is_on { "common_yes" } else { "common_no" });
        let count = card.member_count.map(|count| count.to_string());
        let created = card.created_at.as_ref().map(|date| self.long_day(date));
        let or_unknown = |value: Option<String>| value.unwrap_or_else(|| UNKNOWN.to_string());
        let mut facts = vec![
            CardFact::new("lgj_role_members", or_unknown(count)),
            CardFact::new(
                "lgj_role_position",
                format!("{} / {}", card.position, card.position_count),
            ),
            CardFact::new("lgj_role_color", card.color().to_string()),
            CardFact::new("lgj_role_created", or_unknown(created)),
        ];
        for (label, setting) in [
            ("lgj_role_mentionable", card.mentionable),
            ("lgj_role_hoist", card.hoist),
        ] {
            facts.extend(setting.map(|is_on| CardFact::new(label, yes_or_no(is_on))));
        }
        Rail {
            name: card.name.clone(),
            color: card.color().to_string(),
            pictures: card
                .members
                .iter()
                .take(MOST_PICTURES)
                .map(|holder| self.picture(holder))
                .collect(),
            facts,
            actions_href: self.logs_at("q", &card.name),
            page_href: self.roles_page(),
        }
    }

    /// Beside the word that the role can't be shown.
    pub(super) fn rail_of_none(&self) -> Rail {
        Rail {
            name: text("lv_unknown_role_short"),
            color: NEUTRAL_COLOR.to_string(),
            pictures: Vec::new(),
            facts: Vec::new(),
            actions_href: String::new(),
            page_href: self.roles_page(),
        }
    }

    pub(super) fn summary(&self, card: &RoleCard) -> Summary {
        let shown = card.members.len();
        let count = card.member_count.unwrap_or(shown);
        let counted = |name, count: usize| text_with(name, &[("n", &count.to_string())]);
        Summary {
            members_title: counted("lgj_role_members_n", count),
            members: card
                .members
                .iter()
                .map(|holder| self.member(holder))
                .collect(),
            more: if count > shown {
                counted("lgj_role_more", count - shown)
            } else {
                String::new()
            },
            entries: card
                .recent_entries
                .iter()
                .map(|entry| ShownEntry {
                    when: LocalDate::of(&entry.date_iso, Written::Moment, self.zone),
                    said: entry.said(),
                    href: self.logs_at("entry", &entry.id),
                })
                .collect(),
        }
    }

    pub(super) fn permissions(card: &RoleCard) -> Vec<ShownPermission> {
        card.permissions
            .iter()
            .map(|permission| ShownPermission {
                label: permission.label.clone(),
                is_granted: permission.granted,
                has_changed: permission.recently_changed,
            })
            .collect()
    }

    fn roles_page(&self) -> String {
        link_to(self.visit.guild_id(), ROLES_PAGE)
    }

    /// The page of the logs with `name=value`, empty for who can't open it.
    fn logs_at(&self, name: &str, value: &str) -> String {
        if self.opens_logs {
            let path = format!("{LOGS}{}", query_of(&[(name, value)]));
            link_to(self.visit.guild_id(), &path)
        } else {
            String::new()
        }
    }

    /// Their detailed file, which opens in the window of the sheets.
    fn case_of(&self, id: &str) -> Option<String> {
        let path = format!("{MEMBERS}/{id}/case");
        self.files
            .are_open()
            .then(|| link_to(self.visit.guild_id(), &path))
    }

    fn picture(&self, holder: &Holder) -> Picture {
        let avatar_url = holder.avatar_url.as_deref();
        Picture {
            href: self.case_of(&holder.id),
            ..Picture::of(self.files, &holder.id, &holder.display_name, avatar_url)
        }
    }

    fn member(&self, holder: &Holder) -> ShownMember {
        let name = Some(holder.display_name.as_str());
        ShownMember {
            file: self.case_of(&holder.id),
            ..self
                .files
                .show(&holder.id, name, holder.avatar_url.as_deref())
        }
    }

    /// `21 décembre 2026`, or `21 December 2026`.
    fn long_day(&self, date: &DateTime<Utc>) -> String {
        let day = date.with_timezone(self.zone).date_naive();
        let month = month_and_year(day);
        let month = if current_lang().code() == "fr" {
            month.to_lowercase()
        } else {
            month
        };
        format!("{} {month}", day.day())
    }
}
