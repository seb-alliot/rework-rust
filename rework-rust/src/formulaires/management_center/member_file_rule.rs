//! `POST /dashboard/{guild_id}/management/member-file/save`: a rule of the
//! member's file, saved with the others
//! (`pages::dashboard::configuration::management_center::member_file_writes`).
use runique::prelude::*;

use crate::formulaires::shared::once_each;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MemberFileRule {
    pub form: Forms,
}

impl MemberFileRule {
    pub const NAME: &'static str = "member_file_rule";

    pub fn rule_name(&self) -> String {
        self.cleaned("name").unwrap_or_default()
    }

    pub fn role_ids(&self) -> Vec<String> {
        once_each(self.cleaned_enums("role_ids"))
    }

    /// Empty while no tab was moved.
    pub fn tab_order(&self) -> Vec<String> {
        once_each(self.cleaned_enums("tab_order"))
    }

    pub fn shown_tabs(&self) -> Vec<String> {
        self.cleaned_enums("shown_tabs")
    }

    /// The tab whose arrow was clicked without `member_file_tabs.js`, and whether
    /// it goes up.
    pub fn moved_tab(&self) -> Option<(String, bool)> {
        let moved = self.cleaned::<String>("moved_tab")?;
        let (way, tab) = moved.split_once(':')?;
        Some((tab.to_string(), way == "up"))
    }
}

impl FormAccess for MemberFileRule {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::text("name"));
        // Drawn by the page.
        for name in ["role_ids", "tab_order", "shown_tabs", "moved_tab"] {
            form.field(&HiddenField::new(name));
        }
    }
}

impl RuniqueForm for MemberFileRule {}
