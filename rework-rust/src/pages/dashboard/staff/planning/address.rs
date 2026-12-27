//! The address of the planning: the view, the day, what is shown. Everything on
//! the page is a link to it with one thing changed.
use chrono::NaiveDate;
use runique::prelude::*;

use super::clock::read_day;

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Week,
    /// The phones' instead of the week.
    Day,
    Team,
    List,
    Month,
}

impl View {
    /// With its text and its icon.
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Week, "week", "cal_view_week", "calendar-days"),
        (Self::Team, "team", "planning_layout_team", "users"),
        (Self::List, "list", "cal_view_list", "list"),
        (Self::Month, "month", "cal_view_month", "layout-grid"),
    ];

    pub const ON_PHONES: [(Self, &'static str, &'static str, &'static str); 3] = [
        (Self::Day, "day", "cal_view_day", "calendar"),
        Self::ALL[1],
        Self::ALL[2],
    ];

    fn named(name: Option<&str>) -> Self {
        Self::ALL
            .iter()
            .chain(&Self::ON_PHONES)
            .find(|(_, key, ..)| Some(*key) == name)
            .map_or(Self::Week, |(view, ..)| *view)
    }
}

/// `?view=week&date=2026-12-21&who=id,id&hide=voice,task…`
#[derive(Default, Deserialize)]
pub struct Asked {
    view: Option<String>,
    date: Option<String>,
    /// The staff's records shown, or `all`.
    pub who: Option<String>,
    /// The layers put away.
    pub hide: Option<String>,
    /// `person`: a color by person instead of by layer.
    pub colors: Option<String>,
    /// `always`: Saturday and Sunday stay, even empty.
    pub weekend: Option<String>,
    /// How many minutes the buttons of a task add to its length.
    pub step: Option<String>,
    /// `day`: the panel on the side shows the member's day.
    pub side: Option<String>,
    /// The layer the list keeps.
    pub only: Option<String>,
    pub q: Option<String>,

    // What opens over the page.
    /// `meeting:id`
    pub open: Option<String>,
    /// The kind of thing to add, `at` and `person` filling its form.
    pub new: Option<String>,
    pub at: Option<String>,
    pub until: Option<String>,
    pub person: Option<String>,
    /// The meeting to edit.
    pub edit: Option<String>,
    pub share: Option<String>,
    /// The rights on calls.
    pub calls: Option<String>,
    /// The polls about a date.
    pub polls: Option<String>,
    /// When the staff is free.
    pub availability: Option<String>,

    /// Only what opens, for a bubble over the page.
    pub part: Option<String>,

    /// `/planning/absence`: the kind that "New" proposes first.
    #[serde(skip)]
    pub tab: Option<String>,
}

pub struct Address {
    page: String,
    pub view: View,
    pub day: NaiveDate,
    kept: Vec<(&'static str, String)>,
}

/// In minutes.
const STEPS: [i64; 5] = [15, 30, 60, 120, 240];

const USUAL_STEP: i64 = 60;

/// The kinds with an address of their own.
const TABS: [&str; 4] = ["meeting", "absence", "call", "task"];

impl Asked {
    pub fn first_kind(&self) -> &str {
        self.tab
            .as_deref()
            .filter(|tab| TABS.contains(tab))
            .unwrap_or(TABS[0])
    }

    pub fn is(field: &Option<String>, value: &str) -> bool {
        field.as_deref() == Some(value)
    }

    /// Whether something is open over the page.
    pub fn opens(&self) -> bool {
        let over = [
            &self.open,
            &self.new,
            &self.edit,
            &self.share,
            &self.calls,
            &self.polls,
            &self.availability,
        ];
        over.iter().any(|asked| asked.is_some())
    }

    /// The page once what is over it closes.
    pub fn closed(self) -> Self {
        Self {
            open: None,
            new: None,
            at: None,
            until: None,
            person: None,
            edit: None,
            share: None,
            calls: None,
            polls: None,
            availability: None,
            ..self
        }
    }

    pub fn step(&self) -> i64 {
        let step = self.step.as_deref().and_then(|step| step.parse().ok());
        step.filter(|step| STEPS.contains(step))
            .unwrap_or(USUAL_STEP)
    }

    /// The one after it, the first after the last.
    pub fn next_step(&self) -> i64 {
        let after = STEPS.iter().find(|step| **step > self.step());
        *after.unwrap_or(&STEPS[0])
    }

    pub fn words(&self) -> &str {
        self.q.as_deref().unwrap_or_default().trim()
    }
}

impl Address {
    pub fn of(page: String, asked: &Asked, today: NaiveDate) -> Self {
        let kept = [
            ("view", &asked.view),
            ("date", &asked.date),
            ("who", &asked.who),
            ("hide", &asked.hide),
            ("colors", &asked.colors),
            ("weekend", &asked.weekend),
            ("step", &asked.step),
            ("side", &asked.side),
            ("only", &asked.only),
            ("q", &asked.q),
        ];
        Self {
            page,
            view: View::named(asked.view.as_deref()),
            day: asked.date.as_deref().and_then(read_day).unwrap_or(today),
            kept: kept
                .into_iter()
                .filter_map(|(name, value)| Some((name, value.clone()?)))
                .filter(|(name, value)| !value.is_empty() || *name == "hide")
                .collect(),
        }
    }

    /// Where something of the page is written, `path` being under its own address.
    pub fn to(&self, path: &str) -> String {
        format!("{}{path}", self.page)
    }

    /// The page as it is, once what is over it closes.
    pub fn here(&self) -> String {
        self.with(&[])
    }

    /// The same page with these values; an empty one goes away, but for `hide`:
    /// hiding nothing isn't what the page does by itself.
    pub fn with(&self, changes: &[(&str, &str)]) -> String {
        let is_changed = |name: &str| changes.iter().any(|(changed, _)| *changed == name);
        let kept = self
            .kept
            .iter()
            .filter(|(name, _)| !is_changed(name))
            .map(|(name, value)| (*name, value.as_str()));
        let query: Vec<_> = kept
            .chain(changes.iter().copied())
            .filter(|(name, value)| !value.is_empty() || *name == "hide")
            .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
            .collect();
        if query.is_empty() {
            self.page.clone()
        } else {
            format!("{}?{}", self.page, query.join("&"))
        }
    }

    pub fn at_day(&self, day: NaiveDate) -> String {
        self.with(&[("date", &day.to_string())])
    }

    pub fn opening(&self, key: &str) -> String {
        self.with(&[("open", key)])
    }

    /// What a form has to send again, but for the fields it holds itself.
    pub fn fields_without(&self, own: &[&str]) -> Vec<(&'static str, String)> {
        self.kept
            .iter()
            .filter(|(name, _)| !own.contains(name))
            .cloned()
            .collect()
    }
}
