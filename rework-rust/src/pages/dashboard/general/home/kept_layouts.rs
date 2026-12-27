//! `GET /home/presets`: the layouts the member keeps, listed in their dialog once it
//! opens. The answer of each change of the list.
use runique::prelude::{serde_json::to_string, *};

use super::texts::TEXTS;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_preferences::layout_presets;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

#[derive(Serialize)]
pub struct LayoutsPart {
    here: String,
    layouts: Vec<KeptLayout>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct KeptLayout {
    id: String,
    name: String,
    description: String,
    /// How many blocks it holds, and its day.
    detail: String,
    /// JSON, for the script of the page.
    layout: String,
    /// Of its link, once it is shared.
    share_token: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let part = LayoutsPart::read(&engine, &visit).await?;
    Ok(visit.show_part(LayoutsPart::TEMPLATE, "kept", &part).await)
}

impl LayoutsPart {
    pub const TEMPLATE: &'static str = "pages/dashboard/general/_home_layouts.html";

    pub async fn read(engine: &AEngine, visit: &Visit) -> Result<Self, Failure> {
        let (guild_id, user_id) = (visit.guild_id(), &visit.member.session.user_id);
        let (layouts, zone) = tokio::try_join!(
            layout_presets::kept_by(&engine.db, guild_id, user_id),
            visit.timezone(engine),
        )?;
        let layouts = layouts.into_iter().map(|kept| {
            let blocks = kept.layout.as_array().map(Vec::len);
            let blocks = blocks.map_or_else(|| "?".to_string(), |count| count.to_string());
            let blocks = text_with("home_preset_blocks", &[("n", &blocks)]);
            let day = kept.created_at.and_utc().with_timezone(&zone);
            KeptLayout {
                detail: format!("{blocks} · {}", day.format("%d/%m/%Y")),
                layout: to_string(&kept.layout).unwrap_or_default(),
                id: kept.id,
                name: kept.name,
                description: kept.description.unwrap_or_default(),
                share_token: kept.share_token,
            }
        });
        Ok(Self {
            here: format!("{}/home/presets", link_to(guild_id, "/")),
            layouts: layouts.collect(),
            text: kept_texts(TEXTS),
        })
    }
}
