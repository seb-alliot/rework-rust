//! The points of one member: `POST /dashboard/{guild_id}/reputation/adjustments` and
//! `…/reset/member`. The bot writes them, and gives and takes the roles that go with them.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::field_text;

/// Points given to a member, or taken from them.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PointsAdjustment {
    pub form: Forms,
}

/// The member who loses all their points.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MemberReset {
    pub form: Forms,
}

impl PointsAdjustment {
    pub const NAME: &'static str = "points_adjustment";
    const REMOVES: &'static str = "remove";

    /// What the bot reads for the member `user_id`: the points are under 0 to take
    /// some.
    pub fn body_for(&self, user_id: &str) -> Value {
        let points = field_text(&self.form, "amount").parse::<i64>().unwrap_or(0);
        let takes = field_text(&self.form, "direction") == Self::REMOVES;
        let reason = Some(field_text(&self.form, "reason")).filter(|reason| !reason.is_empty());
        json!({
            "userId": user_id,
            "amount": if takes { points.saturating_neg() } else { points },
            "reason": reason,
        })
    }

    pub fn member(&self) -> &str {
        field_text(&self.form, "userId")
    }
}

impl MemberReset {
    pub const NAME: &'static str = "member_reset";

    pub fn member(&self) -> &str {
        field_text(&self.form, "userId")
    }
}

impl FormAccess for PointsAdjustment {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("userId"));
        form.field(&NumericField::integer("amount"));
        form.field_required("amount", true);
        form.field(&TextField::plaintext("reason"));
        form.field(&TextField::plaintext("direction"));
    }
}

impl FormAccess for MemberReset {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("userId"));
    }
}

impl RuniqueForm for PointsAdjustment {}
impl RuniqueForm for MemberReset {}
