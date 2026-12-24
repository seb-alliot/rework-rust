//! `POST /dashboard/{guild_id}/forms/{form}/steps`: what a candidate goes through
//! once they answered the form.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RecruitmentSteps {
    pub form: Forms,
}

/// `recruitmentFlow.ts` of the bot.
pub const MOST_STEPS: usize = 10;
const LONGEST_TEST: i64 = 365;
const STEP: &str = "step_";
const GRADE: &str = "grade";
const TESTING: &str = "testing_days";

impl RecruitmentSteps {
    pub const NAME: &'static str = "recruitment_steps";

    /// The names of the fields of the step `number`: its own name, and whether it
    /// opens a ticket.
    pub fn step(number: usize) -> [String; 2] {
        [
            format!("{STEP}{number}_name"),
            format!("{STEP}{number}_ticket"),
        ]
    }

    /// The step whose name is sent as `name`.
    pub fn number_in(name: &str) -> Option<usize> {
        name.strip_prefix(STEP)?.strip_suffix("_name")?.parse().ok()
    }

    /// What the bot is sent. It leaves out the steps without a name.
    pub fn body(&self, request: &Page) -> Value {
        let sent = request.prisme.checked_data();
        let mut numbers: Vec<usize> = sent
            .into_iter()
            .flatten()
            .filter_map(|(name, _)| Self::number_in(name))
            .collect();
        numbers.sort_unstable();
        let steps: Vec<Value> = numbers
            .into_iter()
            .map(|number| {
                let [name, ticket] = Self::step(number);
                json!({
                    "name": sent.and_then(|sent| sent.get(&name)),
                    "ticket": sent.is_some_and(|sent| sent.contains_key(&ticket)),
                })
            })
            .collect();
        let grade = self
            .cleaned::<String>(GRADE)
            .filter(|grade| !grade.is_empty());
        json!({
            "recruitmentFlow": {
                "steps": steps,
                "grade": grade,
                "testingDays": self.cleaned::<i64>(TESTING),
            },
        })
    }
}

impl FormAccess for RecruitmentSteps {
    impl_form_access!();

    // Drawn by the page, one for each form that recruits. The steps are read as
    // they were sent: their count isn't known beforehand.
    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(GRADE));
        form.field(
            &NumericField::integer(TESTING)
                .min_i64(0, "")
                .max_i64(LONGEST_TEST, ""),
        );
    }
}

impl RuniqueForm for RecruitmentSteps {}
