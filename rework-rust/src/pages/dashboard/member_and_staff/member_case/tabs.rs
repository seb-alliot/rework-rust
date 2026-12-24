//! The tabs of the file: their order and those hidden, by the role of who reads
//! it, and the groups they are shown in.
use runique::prelude::*;

use page_member_sheet::case_file::CaseFile;
use pages_core::dashboard::shared::{
    figures::measures::{CountedTab, PageTab},
    writing::translated_texts::{number, text},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Staff,
    Summary,
    Identity,
    Activity,
    Statistics,
    Contents,
    Messages,
    Logs,
    Sanctions,
    Applications,
    Invites,
    Connections,
    Linked,
    Notes,
    Wellbeing,
}

/// In their usual order, with the ids `/member-case-layout` knows them by.
const TABS: [(Tab, &str, &str); 15] = [
    (Tab::Staff, "extra", "sx_case_tab"),
    (Tab::Summary, "resume", "mcm_tab_summary"),
    (Tab::Identity, "identite", "mcm_tab_identity"),
    (Tab::Activity, "activite", "mcm_tab_activity"),
    (Tab::Statistics, "analytics", "mcm_tab_analytics"),
    (Tab::Contents, "contenu", "anx_member_content_tab"),
    (Tab::Messages, "messages", "mcm_tab_messages"),
    (Tab::Logs, "logs", "mcm_tab_logs"),
    (Tab::Sanctions, "sanctions", "mcm_tab_sanctions"),
    (Tab::Applications, "candidatures", "mcm_tab_candidates"),
    (Tab::Invites, "invites", "mcm_tab_invites"),
    (Tab::Connections, "connexions", "mcm_tab_connections"),
    (Tab::Linked, "linked_accounts", "mcm_tab_linked"),
    (Tab::Notes, "notes", "mcm_tab_notes"),
    (Tab::Wellbeing, "wellbeing", "wb_tab_label"),
];

const GROUPS: [(&str, &[Tab]); 4] = [
    ("mcm_tab_summary", &[Tab::Summary]),
    (
        "mcm_tab_activity",
        &[Tab::Activity, Tab::Statistics, Tab::Messages, Tab::Contents],
    ),
    (
        "fiche_group_record",
        &[Tab::Sanctions, Tab::Notes, Tab::Logs, Tab::Wellbeing],
    ),
    (
        "fiche_group_profile",
        &[
            Tab::Identity,
            Tab::Connections,
            Tab::Linked,
            Tab::Invites,
            Tab::Applications,
            Tab::Staff,
        ],
    ),
];

impl Tab {
    fn known(self) -> (&'static str, &'static str) {
        TABS.iter()
            .find(|(tab, ..)| *tab == self)
            .map_or(("", ""), |(_, id, name)| (*id, *name))
    }

    pub fn id(self) -> &'static str {
        self.known().0
    }
}

/// `/member-case-layout`: the rule of who reads the file, if one is theirs.
#[derive(Default, Deserialize)]
pub struct LayoutAnswer {
    mine: Option<Layout>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Layout {
    tab_order: Vec<String>,
    hidden_tabs: Vec<String>,
}

/// Those shown, in their order, with what waits in each.
pub struct Tabs(Vec<(Tab, i64)>);

/// A group of tabs, which leads to the first of them.
#[derive(Serialize)]
pub struct Group {
    #[serde(flatten)]
    link: PageTab,
    tabs: Vec<CountedTab>,
}

impl Tabs {
    pub fn of(
        file: &CaseFile,
        layout: Option<LayoutAnswer>,
        sees_wellbeing: bool,
        is_staff: bool,
    ) -> Self {
        let layout = layout.and_then(|answer| answer.mine).unwrap_or_default();
        let mut shown: Vec<_> = TABS
            .iter()
            .filter(|(tab, id, _)| match tab {
                Tab::Summary => true,
                Tab::Wellbeing if !sees_wellbeing => false,
                Tab::Staff if !is_staff => false,
                _ => !layout.hidden_tabs.iter().any(|hidden| hidden == id),
            })
            .collect();
        // Those the rule ranks, then the others in their usual order.
        shown.sort_by_key(|(_, id, _)| {
            let rank = layout.tab_order.iter().position(|ranked| ranked == id);
            rank.unwrap_or(usize::MAX)
        });
        let shown = shown.into_iter().map(|(tab, ..)| (*tab, count(*tab, file)));
        Self(shown.collect())
    }

    pub fn has(&self, tab: Tab) -> bool {
        self.0.iter().any(|(shown, _)| *shown == tab)
    }

    /// The tab `wanted`; the summary without one, the first for one that is hidden.
    pub fn opened(&self, wanted: Option<&str>) -> Tab {
        let wanted = wanted.unwrap_or(Tab::Summary.id());
        let mut shown = self.0.iter().map(|(tab, _)| *tab);
        let first = self.0.first().map_or(Tab::Summary, |(tab, _)| *tab);
        shown.find(|tab| tab.id() == wanted).unwrap_or(first)
    }

    pub fn groups(&self, opened: Tab, here: &str) -> Vec<Group> {
        GROUPS
            .iter()
            .filter_map(|(name, held)| {
                let tabs: Vec<&(Tab, i64)> = self
                    .0
                    .iter()
                    .filter(|(tab, _)| held.contains(tab))
                    .collect();
                let (first, _) = tabs.first()?;
                Some(Group {
                    link: PageTab {
                        label: text(name),
                        icon: "",
                        href: format!("{here}/{}", first.id()),
                        active: held.contains(&opened),
                    },
                    tabs: tabs
                        .iter()
                        .map(|(tab, count)| CountedTab {
                            label: text(tab.known().1),
                            icon: "",
                            href: format!("{here}/{}", tab.id()),
                            active: *tab == opened,
                            count: (*count > 0).then(|| number(*count)),
                        })
                        .collect(),
                })
            })
            .collect()
    }
}

fn count(tab: Tab, file: &CaseFile) -> i64 {
    let listed = match tab {
        Tab::Messages => return file.recent_message_count,
        Tab::Logs => return file.recent_log_count,
        Tab::Sanctions => file.sanctions.len(),
        Tab::Applications => file.candidatures.len(),
        Tab::Invites => file.created_invites.len(),
        Tab::Linked => {
            let suggested = file.cross_server_links.suggestions.iter();
            file.linked_accounts.len() + suggested.filter(|link| !link.already_linked_here).count()
        }
        _ => 0,
    };
    listed as i64
}
