//! `/admin/linked-accounts`: the accounts of the same people over every server,
//! as `admin/LinkedAccounts.svelte`. The links are made server by server; the
//! bot joins them: A with B, and B with C, is one group of three.
mod bot_answers;
mod page_content;

use runique::prelude::*;

use administration_frame::{console::Console, figures::StillFigure, visit::Visit};
use bot_answers::Answer;
use page_content::{GroupLine, LinkedAccounts, More};
use tools::{
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/linked_accounts.html";

const PATH: &str = "/admin/linked-accounts";

const API: &str = "/api/admin/linked-accounts";

const PAGE: &str = "30";

const VALIDATED: &str = "VALIDATED";

const MANUAL: &str = "MANUAL";

const STATUSES: [(&str, &str); 3] = [
    ("", "cns_filter_all"),
    (VALIDATED, "cns_lnk_validated"),
    ("PENDING", "cns_lnk_pending"),
];

/// How many accounts a group has at least.
const SIZES: [&str; 3] = [USUAL_SIZE, "3", "5"];

const USUAL_SIZE: &str = "2";

const TEXTS: &[&str] = &[
    "cns_lnk_detected",
    "cns_lnk_figures",
    "cns_lnk_group",
    "cns_lnk_link_validated",
    "cns_lnk_manual",
    "cns_lnk_members",
    "cns_lnk_none",
    "cns_lnk_none_about",
    "cns_lnk_pending",
    "cns_lnk_search",
    "cns_lnk_size",
    "cns_lnk_status",
    "cns_lnk_truncated",
    "cns_refresh",
    "cns_search_clear",
    "common_close",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    search: String,
    status: String,
    size: String,
    /// How many groups are shown already.
    offset: usize,
}

struct Picked<'a> {
    search: &'a str,
    status: &'static str,
    size: &'static str,
}

pub async fn linked_accounts(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let request = picked.groups(asked.offset);
    let read = visit.ask_bot_or_say::<Answer>(&request);
    let (answer, failure) = match read.await {
        Ok(answer) => (answer, None),
        Err(why) => (Answer::default(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_lnk_desc"));
    let groups = &answer.groups;
    let biggest = groups.iter().map(|group| group.accounts.len()).max();
    let spread = groups.iter().filter(|group| group.guild_count > 1).count();
    let shown = asked.offset + groups.len();
    let page = LinkedAccounts {
        search: picked.search.to_string(),
        figures: vec![
            StillFigure::count("cns_lnk_groups", answer.total),
            StillFigure::count("cns_lnk_accounts", answer.total_accounts),
            StillFigure::count("cns_lnk_biggest", biggest.unwrap_or_default()),
            StillFigure::count("cns_lnk_spread", spread),
        ],
        statuses: STATUSES
            .into_iter()
            .map(|(status, name)| PageTab {
                label: text(name),
                icon: "",
                href: Picked { status, ..picked }.address(0),
                active: status == picked.status,
            })
            .collect(),
        sizes: SIZES
            .into_iter()
            .map(|size| PageTab {
                label: format!("{size}+"),
                icon: "",
                href: Picked { size, ..picked }.address(0),
                active: size == picked.size,
            })
            .collect(),
        is_truncated: answer.truncated,
        more: (failure.is_none() && !groups.is_empty() && shown < answer.total).then(|| More {
            href: picked.address(shown),
            label: text_with(
                "cns_lnk_more",
                &[
                    ("n", &number(shown as i64)),
                    ("total", &number(answer.total as i64)),
                ],
            ),
        }),
        failure,
        groups: answer.groups.into_iter().map(GroupLine::of).collect(),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "linked", &page).await
}

impl<'a> Picked<'a> {
    fn of(asked: &'a Asked) -> Self {
        let mut statuses = STATUSES.into_iter().map(|(status, _)| status);
        let size = SIZES.into_iter().find(|size| *size == asked.size);
        Self {
            search: asked.search.trim(),
            status: statuses
                .find(|status| *status == asked.status)
                .unwrap_or_default(),
            size: size.unwrap_or(USUAL_SIZE),
        }
    }

    /// This page, after the `offset` first groups.
    fn address(&self, offset: usize) -> String {
        let size = if self.size == USUAL_SIZE {
            ""
        } else {
            self.size
        };
        let offset = if offset > 0 {
            offset.to_string()
        } else {
            String::new()
        };
        let query = query_of(&[
            ("search", self.search),
            ("status", self.status),
            ("size", size),
            ("offset", &offset),
        ]);
        format!("{PATH}{query}")
    }

    /// The same as the bot reads it.
    fn groups(&self, offset: usize) -> String {
        let query = query_of(&[
            ("search", self.search),
            ("status", self.status),
            ("minAccounts", self.size),
            ("offset", &offset.to_string()),
            ("limit", PAGE),
        ]);
        format!("{API}{query}")
    }
}
