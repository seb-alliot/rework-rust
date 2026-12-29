//! A grade as it is sent.
use runique::sea_orm::ActiveValue;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::bad_request;
use crate::{formulaires::StaffGrade, team::clearance_levels};
use base_web::response::Failure;
use entities_team::{staff_hierarchy as pole, staff_role::ActiveModel};

pub(super) fn whole_number(sent: &Value) -> Option<i32> {
    let number = sent.as_f64().filter(|number| number.fract() == 0.0)?;
    i32::try_from(number as i64).ok()
}

/// What a write sends of a grade or of a pole. A field left out stays as it is.
pub(in crate::organisation) struct Sent<'a>(pub(in crate::organisation) &'a Value);

impl Sent<'_> {
    pub(in crate::organisation) fn name(&self) -> Result<ActiveValue<String>, Failure> {
        match self.0.get("name") {
            None => Ok(NotSet),
            Some(Value::String(name)) if !name.is_empty() => Ok(Set(name.clone())),
            Some(_) => Err(bad_request(StaffGrade::INVALID)),
        }
    }

    /// A text, or `null` for none; an empty one is none too.
    pub(in crate::organisation) fn text(
        &self,
        name: &str,
    ) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(text)) => {
                Ok(Set(Some(text.clone()).filter(|text| !text.is_empty())))
            }
            Some(_) => Err(bad_request(StaffGrade::INVALID)),
        }
    }

    pub(in crate::organisation) fn number(&self, name: &str) -> Result<ActiveValue<i32>, Failure> {
        let sent = self.0.get(name);
        sent.map_or(Ok(NotSet), |sent| {
            let number = whole_number(sent).ok_or_else(|| bad_request(StaffGrade::INVALID))?;
            Ok(Set(number))
        })
    }

    pub(in crate::organisation) fn switch(&self, name: &str) -> Result<ActiveValue<bool>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Bool(on)) => Ok(Set(*on)),
            Some(_) => Err(bad_request(StaffGrade::INVALID)),
        }
    }

    /// The pole of the grade, one of the server.
    pub(super) async fn pole(
        &self,
        db: &ADb,
        data_id: &str,
    ) -> Result<ActiveValue<Option<String>>, Failure> {
        let sent = self.text("hierarchyId")?;
        check_pole(db, data_id, &sent).await?;
        Ok(sent)
    }

    pub(super) async fn clearance(
        &self,
        db: &ADb,
        data_id: &str,
    ) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get("clearanceLevelId") {
            Some(sent) => Ok(Set(
                clearance_levels::level_to_give(db, data_id, sent).await?
            )),
            None => Ok(NotSet),
        }
    }
}

/// Refuses a grade sent to a pole the server doesn't have.
async fn check_pole(
    db: &ADb,
    data_id: &str,
    pole: &ActiveValue<Option<String>>,
) -> Result<(), Failure> {
    let Set(Some(id)) = pole else {
        return Ok(());
    };
    let known = search!(pole::Entity => Id eq id.as_str(), GuildId eq data_id)
        .count(db)
        .await?;
    if known == 0 {
        return Err(bad_request("api.custom_form_pole_not_found"));
    }
    Ok(())
}

/// What `form`, checked, writes of a grade of the server.
pub(super) async fn changes_of(
    db: &ADb,
    data_id: &str,
    form: &StaffGrade,
) -> Result<ActiveModel, Failure> {
    let mut changes = form.changes();
    check_pole(db, data_id, &changes.hierarchy_id).await?;
    if let Some(level) = form.clearance() {
        let level = clearance_levels::level_to_give(db, data_id, &json!(level)).await?;
        changes.clearance_level_id = Set(level);
    }
    Ok(changes)
}
