//! The forms of the sheet of a tournament, under the names the bot reads. It writes
//! them and holds their limits.
use chrono::NaiveDateTime;
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{field_text, ids_sent, several_ids};

const NAMES: &str = "names";
const PLACES: &str = "places";
const STARTS_AT: &str = "startsAt";
const PLACE: &str = "place";
const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

/// How the seeds are given out.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct StartChoice {
    pub form: Forms,
}

/// A member or a name, to enter or to put in the place of an entrant.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct EntrantChange {
    pub form: Forms,
}

/// Several names at once, one by line.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PastedNames {
    pub form: Forms,
}

/// The place of each in a lobby.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct LobbyPlaces {
    pub form: Forms,
}

/// When and where a match is played.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MatchSchedule {
    pub form: Forms,
}

/// What a field `datetime-local` holds; browsers may add the seconds.
pub(super) fn time_in(form: &Forms, name: &str) -> Option<NaiveDateTime> {
    let at = field_text(form, name);
    let at = at.get(..16).unwrap_or(at);
    NaiveDateTime::parse_from_str(at, FIELD_TIME).ok()
}

impl StartChoice {
    pub const NAME: &'static str = "tournament_start";

    pub fn seeding(&self) -> &str {
        field_text(&self.form, "seeding")
    }
}

impl EntrantChange {
    pub const NAME: &'static str = "tournament_entrant";

    /// Only what was filled.
    pub fn body(&self) -> Value {
        let filled: Map<_, _> = ["userId", "name"]
            .into_iter()
            .map(|name| (name, field_text(&self.form, name)))
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| (name.to_string(), json!(value)))
            .collect();
        Value::Object(filled)
    }
}

impl PastedNames {
    pub const NAME: &'static str = "tournament_names";

    /// The bot leaves out those entered twice.
    pub fn body(&self) -> Value {
        let lines = field_text(&self.form, NAMES).lines().map(str::trim);
        let names: Vec<_> = lines.filter(|name| !name.is_empty()).collect();
        json!({ NAMES: names })
    }
}

impl LobbyPlaces {
    pub const NAME: &'static str = "tournament_places";

    pub fn body(&self) -> Value {
        let places = ids_sent(&self.form, PLACES);
        let places: Vec<i64> = places
            .iter()
            .filter_map(|place| place.parse().ok())
            .collect();
        json!({ PLACES: places })
    }
}

impl MatchSchedule {
    pub const NAME: &'static str = "tournament_schedule";

    /// `None` when it has no time.
    pub fn starts_at(&self) -> Option<NaiveDateTime> {
        time_in(&self.form, STARTS_AT)
    }

    pub fn body(&self, starts_at: Option<DateTime<Utc>>) -> Value {
        json!({ STARTS_AT: starts_at, PLACE: field_text(&self.form, PLACE) })
    }
}

impl FormAccess for StartChoice {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("seeding"));
    }
}

impl FormAccess for EntrantChange {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["userId", "name"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for PastedNames {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(NAMES));
    }
}

impl FormAccess for LobbyPlaces {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, PLACES);
    }
}

impl FormAccess for MatchSchedule {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [STARTS_AT, PLACE] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for StartChoice {}
impl RuniqueForm for EntrantChange {}
impl RuniqueForm for PastedNames {}
impl RuniqueForm for LobbyPlaces {}
impl RuniqueForm for MatchSchedule {}
