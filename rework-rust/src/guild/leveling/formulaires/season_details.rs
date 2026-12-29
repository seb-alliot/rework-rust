//! `POST /dashboard/{guild_id}/seasons`: a season, new or changed. The route
//! that writes it checks what goes across its fields.
//!
//! Its rewards are two lists of lines. Each line has its own numbered fields,
//! `rewards_0_from`…: the page only draws those in use.
use runique::chrono::NaiveDate;
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SeasonDetails {
    pub form: Forms,
}

/// The rewards for a rank, or for an amount of XP.
pub struct PrizeList {
    pub name: &'static str,
    /// What the route calls the rank, or the XP.
    from: &'static str,
    /// The limits of the route.
    pub most_lines: usize,
    highest: i64,
}

pub const REWARDS: PrizeList = PrizeList {
    name: "rewards",
    from: "rank",
    most_lines: 10,
    highest: 100,
};
pub const TIERS: PrizeList = PrizeList {
    name: "tiers",
    from: "minXp",
    most_lines: 5,
    highest: 10_000_000,
};

/// A reward, as a line of its list shows it.
pub struct PrizeLine<'a> {
    pub from: Option<i64>,
    pub role_id: &'a str,
    pub coins: i64,
    pub is_taken_back: bool,
}

const LONGEST_NAME: u32 = 80;
const MOST_COINS: i64 = 1_000_000;

const TITLE: &str = "name";
const START: &str = "start_date";
const END: &str = "end_date";
const CHANNEL: &str = "announce_channel_id";
const RENEWS: &str = "auto_renew";
const REMINDS: &str = "remind_before_end";
const TOP_ROLE: &str = "top_role_id";

impl PrizeList {
    pub fn named(name: &str) -> Option<Self> {
        [REWARDS, TIERS].into_iter().find(|list| list.name == name)
    }

    /// The field `part` of the line `at`: `from`, `role`, `coins` or `back`.
    pub fn field(&self, at: usize, part: &str) -> String {
        format!("{}_{at}_{part}", self.name)
    }
}

impl SeasonDetails {
    pub const NAME: &'static str = "season";

    /// Gives the lists their choices, as `(id, name)`: before `try_form`.
    pub fn offer(&mut self, channels: Vec<(String, String)>, roles: &[(String, String)]) {
        let form = self.forms_mut();
        form.field_choices(CHANNEL, "", channels);
        form.field_choices(TOP_ROLE, "", roles.to_vec());
        for list in [REWARDS, TIERS] {
            for at in 0..list.most_lines {
                form.field_choices(&list.field(at, "role"), "", roles.to_vec());
            }
        }
    }

    pub fn show_dates(&mut self, start: NaiveDate, end: NaiveDate) {
        self.add_value(START, &start.to_string());
        self.add_value(END, &end.to_string());
    }

    /// The first day of a season under way: it doesn't change any more.
    pub fn lock_start(&mut self, start: NaiveDate) {
        self.add_value(START, &start.to_string());
        self.forms_mut().field_disabled(START, true);
    }

    pub fn show_name(&mut self, name: &str) {
        self.add_value(TITLE, name);
    }

    pub fn show_channel(&mut self, channel_id: &str) {
        self.add_value(CHANNEL, channel_id);
    }

    pub fn show_top_role(&mut self, role_id: &str) {
        self.add_value(TOP_ROLE, role_id);
    }

    pub fn show_switches(&mut self, renews: bool, reminds: bool) {
        self.add_value(RENEWS, &renews.to_string());
        self.add_value(REMINDS, &reminds.to_string());
    }

    /// Fills the line `at` of `list`.
    pub fn show_line(&mut self, list: &PrizeList, at: usize, line: &PrizeLine) {
        let from = line.from.map(|from| from.to_string()).unwrap_or_default();
        self.add_value(&list.field(at, "from"), &from);
        self.add_value(&list.field(at, "role"), line.role_id);
        self.add_value(&list.field(at, "coins"), &line.coins.to_string());
        self.add_value(&list.field(at, "back"), &line.is_taken_back.to_string());
    }

    /// The lines of `list` in use.
    pub fn lines(&self, list: &PrizeList) -> Vec<usize> {
        (0..list.most_lines)
            .filter(|at| {
                ["from", "role", "coins"]
                    .iter()
                    .any(|part| !self.written(&list.field(*at, part)).is_empty())
            })
            .collect()
    }

    pub fn is_taken_back(&self, list: &PrizeList, at: usize) -> bool {
        self.is_on(&list.field(at, "back"))
    }

    pub fn has_channel(&self) -> bool {
        !self.written(CHANNEL).is_empty()
    }

    pub fn start(&self) -> Option<NaiveDate> {
        self.cleaned(START)
    }

    pub fn end(&self) -> Option<NaiveDate> {
        self.cleaned(END)
    }

    /// What the route is sent, without the dates: the clock of the server says when
    /// they are.
    pub fn body(&self) -> Map<String, Value> {
        let body = json!({
            "name": self.written(TITLE),
            "announceChannelId": self.picked(CHANNEL),
            "autoRenew": self.is_on(RENEWS),
            "remindBeforeEnd": self.is_on(REMINDS),
            "topRoleId": self.picked(TOP_ROLE),
            "rewards": self.prizes(&REWARDS),
            "tiers": self.prizes(&TIERS),
        });
        match body {
            Value::Object(body) => body,
            _ => Map::new(),
        }
    }

    fn prizes(&self, list: &PrizeList) -> Vec<Value> {
        self.lines(list)
            .into_iter()
            .map(|at| {
                let whole = |part| self.written(&list.field(at, part)).parse::<i64>().ok();
                let mut prize = json!({
                    "roleId": self.picked(&list.field(at, "role")),
                    "coins": whole("coins"),
                    "rotate": self.is_taken_back(list, at),
                });
                prize[list.from] = whole("from").into();
                prize
            })
            .collect()
    }

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    fn picked(&self, name: &str) -> Option<&str> {
        Some(self.written(name)).filter(|id| !id.is_empty())
    }

    fn written(&self, name: &str) -> &str {
        let field = self.form.fields().get(name);
        field.map(|field| field.value().trim()).unwrap_or_default()
    }
}

impl FormAccess for SeasonDetails {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let text = |name: &str| t(&format!("dashboard.{name}")).into_owned();
        form.field(&TextField::text(TITLE).max_length(LONGEST_NAME, ""));
        form.field_required(TITLE, true)
            .field_placeholder(TITLE, &text("sea_name_ph"));
        for (name, described_by) in [(START, "start-help"), (END, "")] {
            form.field(&DateField::new(name));
            form.field_required(name, true);
            if !described_by.is_empty() {
                form.field_attr(name, "aria-describedby", described_by);
            }
        }
        for (name, none, described_by) in [
            (CHANNEL, "sea_announce_channel_none", "channel-help"),
            (TOP_ROLE, "sea_role_none", "top-role-help"),
        ] {
            form.field(&ChoiceField::new(name));
            form.field_placeholder(name, &text(none))
                .field_attr(name, "data-searchable-select", "")
                .field_attr(name, "data-clearable", "")
                .field_attr(name, "data-placeholder", &text(none))
                .field_attr(name, "data-show-id", "false")
                .field_attr(name, "aria-describedby", described_by);
        }
        for (name, label) in [
            (RENEWS, "sea_auto_renew_label"),
            (REMINDS, "sea_reminder_label"),
        ] {
            form.field(&BooleanField::new(name));
            form.field_attr(name, "aria-label", &text(label));
        }
        for list in [REWARDS, TIERS] {
            for at in 0..list.most_lines {
                Self::register_line(form, &list, at, &text("sea_role_none"));
            }
        }
    }
}

impl SeasonDetails {
    fn register_line(form: &mut Forms, list: &PrizeList, at: usize, no_role: &str) {
        // `required` is for the browser alone: a line not in use sends nothing.
        let from = list.field(at, "from");
        form.field(
            &NumericField::integer(&from)
                .min_i64(1, "")
                .max_i64(list.highest, ""),
        );
        form.field_attr(&from, "required", "");
        if list.name == TIERS.name {
            form.field_placeholder(&from, "1000");
        }
        let role = list.field(at, "role");
        form.field(&ChoiceField::new(&role));
        form.field_placeholder(&role, no_role);
        let coins = list.field(at, "coins");
        form.field(
            &NumericField::integer(&coins)
                .min_i64(0, "")
                .max_i64(MOST_COINS, ""),
        );
        form.field_attr(&coins, "required", "");
        // Drawn by the page.
        form.field(&BooleanField::new(&list.field(at, "back")));
    }
}

impl RuniqueForm for SeasonDetails {}
