//! The members of the staff, where only their names are shown.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use entities_team::staff_member;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member::Entity")]
pub(crate) struct Named {
    id: String,
    pub(crate) user_id: String,
    pub(crate) username: Option<String>,
    pub(crate) display_name: Option<String>,
    pub(crate) grade: String,
}

/// The members `lines` name, by their line in the staff.
pub(crate) async fn named_staff(
    db: &ADb,
    lines: HashSet<&str>,
) -> Result<HashMap<String, Named>, DbErr> {
    if lines.is_empty() {
        return Ok(HashMap::new());
    }
    let members: Vec<Named> = search!(staff_member::Entity => Id in (lines))
        .into_select()
        .into_partial_model()
        .all(db)
        .await?;
    Ok(members
        .into_iter()
        .map(|member| (member.id.clone(), member))
        .collect())
}
