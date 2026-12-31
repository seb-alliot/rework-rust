//! The form of a season, new or saved. The bot checks what it is sent.
use runique::{
    chrono::{NaiveDate, TimeDelta},
    http::request::Request as Page,
    prelude::*,
};

use super::{
    Reader,
    announcements::{self, Announcement},
    answer::{Season, Status},
    prizes::Prize,
};
use dashboard_frame::people::assignable_roles::Refusal;
use guild_leveling::formulaires::{PrizeLine, PrizeList, REWARDS, SeasonDetails, TIERS};
use tools::{
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::{text, text_with},
};

const USUAL_LENGTH: TimeDelta = TimeDelta::days(30);

/// The form, and what the page shows around its fields.
#[derive(Serialize)]
pub struct Editor {
    form: SeasonDetails,
    title: String,
    description: String,
    save: String,
    /// Where it is sent, and its lines are asked for.
    action: String,
    lines: String,
    /// Where it leads when it is left.
    after: String,
    start_hint: String,
    has_channel: bool,
    /// Its first day has come but another season is running.
    waits: Option<String>,
    /// Why some of the roles can't be given.
    refusals: Vec<String>,
    rewards: Lines,
    tiers: Lines,
    economy_is_off: bool,
    announcements: Vec<Announcement>,
}

/// The rewards for a rank, or for an amount of XP.
#[derive(Serialize)]
struct Lines {
    rows: Vec<Line>,
    most_rows: usize,
}

/// As `components/seasons/prize_rows.html` takes it: the names of its fields.
#[derive(Serialize)]
pub struct Line {
    /// The rank, or the XP.
    from: String,
    role: String,
    coins: String,
    back: String,
    is_taken_back: bool,
}

/// The first and the last instant a season is shown with.
struct Dates {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

impl Dates {
    fn of(edited: Option<&Season>, reader: &Reader) -> Self {
        if let Some(season) = edited {
            return Self {
                start: season.start_date,
                end: season.end_date,
            };
        }
        let now = Utc::now();
        // A season can't open before the one under way ends.
        let running = reader.answer.active_season.as_ref();
        let start = running.map_or(now, |running| {
            Ord::max(now, running.end_date + TimeDelta::seconds(1))
        });
        Self {
            start,
            end: start + USUAL_LENGTH,
        }
    }
}

fn is_under_way(edited: Option<&Season>) -> bool {
    edited.is_some_and(|season| season.status == Status::Active)
}

/// The form with its choices: filled from what was sent, else empty.
pub fn sent_form(request: &Page, edited: Option<&Season>, reader: &Reader) -> SeasonDetails {
    let mut form = request.form::<SeasonDetails>(SeasonDetails::NAME);
    let channel_id = edited.and_then(|season| season.announce_channel_id.as_deref());
    let channels = with_missing_ids(reader.channels.clone(), channel_id.into_iter(), "");
    let roles = roles_for(edited, reader);
    form.offer(named(channels), &named(roles));
    if is_under_way(edited) {
        form.lock_start(day_of(&Dates::of(edited, reader).start, reader));
    }
    form
}

fn roles_for(edited: Option<&Season>, reader: &Reader) -> Vec<Choice> {
    let saved = edited.map(Season::role_ids).unwrap_or_default();
    reader.roles.choices(&saved)
}

pub fn named(choices: Vec<Choice>) -> Vec<(String, String)> {
    choices
        .into_iter()
        .map(|Choice { id, name }| (id, name))
        .collect()
}

fn day_of(at: &DateTime<Utc>, reader: &Reader) -> NaiveDate {
    at.with_timezone(&reader.zone).date_naive()
}

/// The form as the season is saved.
fn saved_form(request: &Page, edited: Option<&Season>, reader: &Reader) -> SeasonDetails {
    let mut form = sent_form(request, edited, reader);
    let dates = Dates::of(edited, reader);
    form.show_dates(day_of(&dates.start, reader), day_of(&dates.end, reader));
    let Some(season) = edited else {
        return form;
    };
    form.show_name(&season.name);
    form.show_channel(season.announce_channel_id.as_deref().unwrap_or_default());
    form.show_top_role(season.top_role_id.as_deref().unwrap_or_default());
    form.show_switches(season.auto_renew, season.remind_before_end);
    show_prizes(&mut form, &REWARDS, season.rewards(), |target| target.rank);
    show_prizes(&mut form, &TIERS, season.tiers(), |target| target.min_xp);
    form
}

fn show_prizes<For>(
    form: &mut SeasonDetails,
    list: &PrizeList,
    prizes: &[Prize<For>],
    from: fn(&For) -> i64,
) {
    for (at, prize) in prizes.iter().enumerate() {
        let line = PrizeLine {
            from: Some(from(&prize.target)),
            role_id: prize.role_id.as_deref().unwrap_or_default(),
            coins: prize.coins,
            is_taken_back: prize.rotate,
        };
        form.show_line(list, at, &line);
    }
}

impl Editor {
    /// `action`: where it is sent; `refused`: the form as it was sent, with its
    /// errors.
    pub fn of(
        request: &Page,
        action: String,
        edited: Option<&Season>,
        refused: Option<SeasonDetails>,
        reader: &Reader,
    ) -> Self {
        let form = refused.unwrap_or_else(|| saved_form(request, edited, reader));
        let keeps_start = is_under_way(edited);
        let running = reader.answer.active_season.as_ref();
        let has_begun = Dates::of(edited, reader).start <= Utc::now();
        Self {
            title: text(if edited.is_some() {
                "sea_edit_title"
            } else {
                "sea_create_title"
            }),
            description: edited.map_or_else(
                || text("sea_create_subtitle"),
                |season| format!("#{}", season.number),
            ),
            save: text(if edited.is_some() {
                "sea_btn_save"
            } else {
                "sea_btn_create"
            }),
            action,
            lines: format!("{}/lines", reader.address),
            after: if keeps_start {
                reader.address.to_owned()
            } else {
                reader.all_address()
            },
            start_hint: text(if keeps_start {
                "sea_start_locked_hint"
            } else {
                "sea_start_hint"
            }),
            has_channel: form.has_channel(),
            waits: running
                .filter(|_| !keeps_start && has_begun)
                .map(|running| text_with("sea_editor_queued", &[("name", &running.name)])),
            refusals: reader
                .roles
                .refusals(&roles_for(edited, reader))
                .into_iter()
                .map(Refusal::reason)
                .collect(),
            rewards: Lines::of(&form, &REWARDS),
            tiers: Lines::of(&form, &TIERS),
            economy_is_off: !reader.economy_is_on,
            announcements: edited
                .map(|season| announcements::announcements_of_season(season, reader))
                .unwrap_or_default(),
            form,
        }
    }
}

impl Lines {
    fn of(form: &SeasonDetails, list: &PrizeList) -> Self {
        let lines = form.lines(list).into_iter();
        Self {
            rows: lines.map(|at| Line::at(form, list, at)).collect(),
            most_rows: list.most_lines,
        }
    }
}

impl Line {
    pub fn at(form: &SeasonDetails, list: &PrizeList, at: usize) -> Self {
        Self {
            from: list.field(at, "from"),
            role: list.field(at, "role"),
            coins: list.field(at, "coins"),
            back: list.field(at, "back"),
            is_taken_back: form.is_taken_back(list, at),
        }
    }
}
