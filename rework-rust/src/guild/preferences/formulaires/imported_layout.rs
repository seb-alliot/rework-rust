//! `POST /api/dashboard/guilds/{guild_id}/layout-presets/import`: a layout
//! someone else shared, kept as the member's own and private
//! (`guild::preferences::layout_presets::import`, which gives `guild_id` and
//! `creator_id`).
use runique::{prelude::*, translation::t};

use super::layout_content;
use entities_settings::dashboard_layout_preset;

#[form(schema = dashboard_layout_preset, fields = [name, description, layout])]
pub struct ImportedLayout;

impl ImportedLayout {
    pub const NAME: &'static str = "imported_layout";
}

#[async_trait]
impl RuniqueForm for ImportedLayout {
    fn customize(form: &mut Forms) {
        layout_content::customize(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "layout" => return layout_content::clean_layout(self),
            "description" if self.cleaned::<String>(name).is_none() => {
                self.add_value(name, &t("api.preset_imported"));
            }
            _ => {}
        }
        true
    }
}
