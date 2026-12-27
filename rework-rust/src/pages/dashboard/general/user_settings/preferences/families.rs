//! Where each family of notifications reaches the member.
use runique::{prelude::*, utils::aliases::ADb};

use entities_settings::notification_preference::{Column, Entity, Model};
use member_notifications::CATEGORIES;
use tools::{
    page::icon_names::category_icon,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// Where a family of notifications reaches the member.
#[derive(Serialize)]
pub struct Family {
    pub(super) category: &'static str,
    label: String,
    icon: &'static str,
    dashboard: bool,
    /// Private messages on Discord.
    dm: bool,
    /// A daily summary instead of the private messages.
    digest: bool,
}

/// A family alone, once it is changed.
#[derive(Serialize)]
pub struct FamilyRow {
    family: Family,
    here: String,
    text: &'static Texts,
}

impl FamilyRow {
    /// `None` for a family that doesn't exist.
    pub async fn read(
        db: &ADb,
        user_id: &str,
        category: &str,
        here: String,
    ) -> Result<Option<Self>, DbErr> {
        let Some(category) = CATEGORIES.into_iter().find(|known| *known == category) else {
            return Ok(None);
        };
        let saved = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Category.eq(category))
            .one(db)
            .await?;
        Ok(Some(Self {
            family: Family::of(category, saved.as_ref()),
            here,
            text: kept_texts(&["ntf_prefs_dashboard", "ntf_prefs_digest", "ntf_prefs_dm"]),
        }))
    }
}

impl Family {
    /// Without a line, a family reaches the dashboard and the private messages.
    pub(super) fn of(category: &'static str, saved: Option<&Model>) -> Self {
        Self {
            category,
            label: family_label(category),
            icon: category_icon(category),
            dashboard: saved.is_none_or(|row| row.dashboard),
            dm: saved.is_none_or(|row| row.dm),
            digest: saved.is_some_and(|row| row.digest),
        }
    }
}

fn family_label(category: &str) -> String {
    text(match category {
        "staff" => "ntf_cat_staff",
        "planning" => "ntf_cat_planning",
        "recruitment" => "ntf_cat_recruitment",
        "moderation" => "ntf_cat_moderation",
        "security" => "ntf_cat_security",
        "tickets" => "ntf_cat_tickets",
        "community" => "ntf_cat_community",
        _ => "ntf_cat_system",
    })
}
