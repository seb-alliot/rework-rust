//! `POST /dashboard/{guild_id}/onboarding/levels`: how fast the levels go up, and the
//! roles they give: those to make, or some the server has.
use runique::prelude::*;

use form_shared::settings_parts::field_text;

const RHYTHM: &str = "rhythm";
const ROLES: &str = "roles";
const LADDER: &str = "ladder";
const COUNT: &str = "count";
/// `roles`, when they are to be made.
const TO_MAKE: &str = "create";

/// What was picked, by its key: the page that offers them knows what each is worth.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct FirstLevels {
    pub form: Forms,
}

impl FirstLevels {
    pub const NAME: &'static str = "first_levels";
    /// The levels a role of the server may be given at.
    pub const TIERS: [i32; 3] = [5, 15, 30];

    /// The field of the role given at `level`.
    pub fn role_field(level: i32) -> String {
        format!("level_{level}")
    }

    pub fn rhythm(&self) -> &str {
        field_text(&self.form, RHYTHM)
    }

    /// The family of names and the number of the roles to make, if any is.
    pub fn roles_to_make(&self) -> Option<(&str, usize)> {
        let count = field_text(&self.form, COUNT).parse().unwrap_or_default();
        (field_text(&self.form, ROLES) == TO_MAKE).then(|| (field_text(&self.form, LADDER), count))
    }

    /// The roles of the server that were picked, with their level.
    pub fn picked_roles(&self) -> Vec<(i32, &str)> {
        Self::TIERS
            .into_iter()
            .map(|level| (level, field_text(&self.form, &Self::role_field(level))))
            .filter(|(_, role)| !role.is_empty())
            .collect()
    }
}

impl FormAccess for FirstLevels {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [RHYTHM, ROLES, LADDER, COUNT] {
            form.field(&TextField::plaintext(name));
        }
        for level in Self::TIERS {
            form.field(&TextField::plaintext(&Self::role_field(level)));
        }
    }
}

impl RuniqueForm for FirstLevels {}
