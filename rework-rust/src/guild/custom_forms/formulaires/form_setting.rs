//! `POST /dashboard/{guild_id}/forms/{form}/settings`: a setting of a form, saved
//! as soon as it is changed. The page sends that one alone.
use runique::chrono::{NaiveDateTime, SecondsFormat};
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct FormSetting {
    pub form: Forms,
}

/// Nothing, or 0, is no limit. Each with the name the bot gives it.
const LIMITS: [(&str, &str); 4] = [
    ("max_submissions_per_user", "maxSubmissionsPerUser"),
    ("max_submissions", "maxSubmissions"),
    ("max_pending_candidatures", "maxPendingCandidatures"),
    ("max_accepted_candidatures", "maxAcceptedCandidatures"),
];
const HIGHEST_LIMIT: i64 = 10_000;
const POLE: &str = "hierarchy_id";
/// Which accepted applications count towards the limit.
const COUNTS: &str = "accepted_cap_mode";
const CLOSES: &str = "closes_at";
/// The zone the date is written in: that of the browser, once its script said so.
const ZONE: &str = "timezone";

impl FormSetting {
    pub const NAME: &'static str = "form_setting";

    /// What the bot is sent. `read`: the instant of a time written in the zone of
    /// that name.
    pub fn body(
        &self,
        request: &Page,
        read: impl Fn(&str, NaiveDateTime) -> DateTime<Utc>,
    ) -> Value {
        let mut body = json!({});
        let Some(sent) = request.prisme.checked_data() else {
            return body;
        };
        for (name, for_bot) in LIMITS {
            if sent.contains_key(name) {
                body[for_bot] = json!(self.cleaned::<i64>(name));
            }
        }
        if sent.contains_key(POLE) {
            body["hierarchyId"] = json!(self.text(POLE));
        }
        if let Some(counts) = self.text(COUNTS) {
            body["acceptedCapMode"] = json!(counts);
        }
        if sent.contains_key(CLOSES) {
            let zone = self.text(ZONE).unwrap_or_default();
            let at = self.cleaned::<NaiveDateTime>(CLOSES);
            let at = at.map(|at| read(&zone, at).to_rfc3339_opts(SecondsFormat::Millis, true));
            body["closesAt"] = json!(at);
        }
        body
    }

    fn text(&self, name: &str) -> Option<String> {
        self.cleaned::<String>(name)
            .filter(|value| !value.is_empty())
    }
}

impl FormAccess for FormSetting {
    impl_form_access!();

    // Drawn by the page: there is one form for each setting of each card.
    fn register_fields(form: &mut Forms) {
        for (name, _) in LIMITS {
            form.field(
                &NumericField::integer(name)
                    .min_i64(0, "")
                    .max_i64(HIGHEST_LIMIT, ""),
            );
        }
        for name in [POLE, COUNTS, ZONE] {
            form.field(&TextField::plaintext(name));
        }
        form.field(&DateTimeField::new(CLOSES));
    }
}

impl RuniqueForm for FormSetting {}
