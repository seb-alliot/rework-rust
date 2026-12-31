//! `POST /api/dashboard/guilds/{guild_id}/layout-presets`: a layout of the home
//! page, kept under a name (`guild::preferences::layout_presets::create`, which
//! gives `guild_id` and `creator_id`).
use runique::prelude::*;

use super::layout_content;
use entities_settings::dashboard_layout_preset;
use form_shared::name_field_as;

#[form(schema = dashboard_layout_preset, fields = [name, description, layout, is_public])]
pub struct LayoutPreset;

impl LayoutPreset {
    pub const NAME: &'static str = "layout_preset";
}

#[async_trait]
impl RuniqueForm for LayoutPreset {
    fn customize(form: &mut Forms) {
        layout_content::customize(form);
        name_field_as(form, "is_public", "isPublic");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "layout" || layout_content::clean_layout(self)
    }
}
