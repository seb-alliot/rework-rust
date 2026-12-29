//! The accounts already linked: those to validate, those settled.
use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_core::access::Own;
use guild_members::double_accounts;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{day, text, text_with},
};

/// The filters, with their tone.
const STATUSES: [(&str, &str, &str); 4] = [
    ("ALL", "da_filter_all", "primary"),
    ("PENDING", "da_filter_pending", "warning"),
    ("VALIDATED", "da_filter_validated", "success"),
    ("REJECTED", "da_filter_rejected", "error"),
];

/// `/linked-accounts`: its first page, 50 links.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    data: Vec<Link>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
    status: String,
    #[serde(rename = "type", default)]
    kind: String,
    reason: Option<String>,
    created_at: DateTime<Utc>,
    user1_id: String,
    user2_id: String,
    user1: Account,
    user2: Account,
}

#[derive(Deserialize)]
struct Account {
    tag: Option<String>,
    avatar: Option<String>,
}

#[derive(Serialize)]
pub struct Links {
    filters: Vec<Filter>,
    /// The filter picked.
    #[serde(skip)]
    pub(super) status: &'static str,
    /// What the empty list says.
    empty: String,
    links: Vec<ShownLink>,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
    tone: &'static str,
}

#[derive(Serialize)]
struct ShownLink {
    id: String,
    /// `pending`, `validated` or `rejected`.
    status: String,
    status_label: String,
    date: String,
    first: ShownMember,
    second: ShownMember,
    reason: String,
    kind: String,
}

impl Links {
    /// `None` when the bot doesn't answer.
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        status: Option<&str>,
        here: &str,
        zone: &Tz,
    ) -> Option<Self> {
        let answer = read_answer::<Answer>(async {
            double_accounts::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in("/linked-accounts")?,
            )
            .await
        })
        .await?;
        let status = STATUSES
            .iter()
            .map(|(value, ..)| *value)
            .find(|value| Some(*value) == status)
            .unwrap_or_else(|| {
                // The page opens on the links to confirm, while there are some.
                let is_waiting = answer.data.iter().any(|link| link.status == "PENDING");
                if is_waiting { "PENDING" } else { "ALL" }
            });
        let shown = |account: &Account, id: &str| {
            let tag = account.tag.as_deref().unwrap_or(id);
            members.show(id, Some(&format!("@{tag}")), account.avatar.as_deref())
        };
        Some(Self {
            filters: STATUSES
                .iter()
                .map(|(value, label, tone)| Filter {
                    label: text(label),
                    href: format!("{here}?status={value}"),
                    active: *value == status,
                    tone,
                })
                .collect(),
            status,
            empty: if status == "ALL" {
                text("da_no_linked_account")
            } else {
                text_with("da_no_link_filtered", &[("status", status)])
            },
            links: answer
                .data
                .into_iter()
                .filter(|link| status == "ALL" || link.status == status)
                .map(|link| ShownLink {
                    id: link.id,
                    status: link.status.to_lowercase(),
                    status_label: text(match link.status.as_str() {
                        "VALIDATED" => "da_link_validated",
                        "PENDING" => "da_link_pending",
                        _ => "da_link_rejected",
                    }),
                    date: day(&link.created_at, zone),
                    first: shown(&link.user1, &link.user1_id),
                    second: shown(&link.user2, &link.user2_id),
                    reason: link.reason.unwrap_or_default(),
                    kind: link.kind,
                })
                .collect(),
        })
    }
}
