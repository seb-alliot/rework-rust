//! `POST /dashboard/{guild_id}/events/edit/{event_id}/challenges`: a challenge of a
//! CTF, new or changed.
use runique::prelude::*;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CtfChallenge {
    pub form: Forms,
}

const TEXTS: [&str; 4] = ["title", "description", "flag", "image_url"];
const NUMBERS: [&str; 2] = ["points", "xp_reward"];
const ROLE: &str = "role_id_reward";
/// What a challenge without points is worth.
const USUAL_POINTS: i32 = 100;

/// What the form holds.
pub struct Written {
    pub title: String,
    pub description: String,
    pub flag: String,
    pub points: i32,
    pub xp_reward: i32,
    pub role_id: Option<String>,
    pub image_url: Option<String>,
}

impl CtfChallenge {
    pub const NAME: &'static str = "ctf_challenge";

    /// Gives the list its roles, as `(id, name)`: before `try_form`.
    pub fn offer(&mut self, roles: Vec<(String, String)>) {
        self.forms_mut().field_choices(ROLE, "", roles);
    }

    pub fn show(&mut self, written: &Written) {
        self.add_value("title", &written.title);
        self.add_value("description", &written.description);
        self.add_value("flag", &written.flag);
        self.add_value("points", &written.points.to_string());
        self.add_value("xp_reward", &written.xp_reward.to_string());
        self.add_value(ROLE, written.role_id.as_deref().unwrap_or_default());
        self.add_value(
            "image_url",
            written.image_url.as_deref().unwrap_or_default(),
        );
    }

    pub fn written(&self) -> Written {
        let number = |name| self.value(name).trim().parse().unwrap_or(0);
        let optional = |name| Some(self.value(name)).filter(|value| !value.is_empty());
        Written {
            title: self.value("title"),
            description: self.value("description"),
            flag: self.value("flag"),
            points: Some(number("points"))
                .filter(|points| *points != 0)
                .unwrap_or(USUAL_POINTS),
            xp_reward: number("xp_reward"),
            role_id: optional(ROLE),
            image_url: optional("image_url"),
        }
    }

    fn value(&self, name: &str) -> String {
        let field = self.form.fields().get(name);
        field
            .map(|field| field.value().to_string())
            .unwrap_or_default()
    }
}

impl FormAccess for CtfChallenge {
    impl_form_access!();

    // Drawn by the page: there is one form for each challenge, whose fields can't
    // all have the same `id`.
    fn register_fields(form: &mut Forms) {
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        for name in NUMBERS {
            form.field(
                &NumericField::integer(name)
                    .min_i64(0, "")
                    .max_i64(i64::from(i32::MAX), ""),
            );
        }
        form.field(&ChoiceField::new(ROLE));
    }
}

impl RuniqueForm for CtfChallenge {}
