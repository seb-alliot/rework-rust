//! `PUT /api/user/rank-card`: the look of a member's rank card
//! (`user::rank_card::save_rank_card`, which keeps what isn't sent and checks what the
//! member earned: the background, the decors, the title and the badges).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base::common::writing::format::strings_in;
use entities_progression::rank_card_preference;
use form_shared::{leave_labels_to_page, sent_in_camel_case};
use rank_card_catalogue::{EMOJIS, FONTS, MAX_EMOJIS, USUAL_FONT};

#[form(
    schema = rank_card_preference,
    fields = [
        background_id, font_id, emojis, frame_id, pattern_id, bar_style_id, title_id, badges
    ]
)]
pub struct RankCard;

impl RankCard {
    pub const NAME: &'static str = "rank_card";

    /// The card, as `user::rank_card::save_rank_card` reads it.
    pub fn sent(&self) -> Value {
        let named = |name: &str| self.cleaned::<String>(name);
        let listed = |name: &str| self.cleaned::<Value>(name).unwrap_or_default();
        json!({
            "backgroundId": named("background_id"),
            "fontId": named("font_id"),
            "emojis": listed("emojis"),
            "frameId": named("frame_id"),
            "patternId": named("pattern_id"),
            "barStyleId": named("bar_style_id"),
            "titleId": named("title_id"),
            "badges": listed("badges"),
        })
    }
}

#[async_trait]
impl RuniqueForm for RankCard {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Anything wrong gives way to the usual choice, never to a refusal.
        for name in [
            "background_id",
            "font_id",
            "emojis",
            "frame_id",
            "pattern_id",
            "bar_style_id",
            "badges",
        ] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "font_id" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                if FONTS.iter().all(|font| font.id != sent) {
                    self.add_value(name, USUAL_FONT);
                }
            }
            "emojis" => {
                let sent = self.cleaned::<Value>(name).unwrap_or_default();
                let mut picked: Vec<&str> = Vec::new();
                for emoji in strings_in(&sent) {
                    if EMOJIS.iter().any(|(known, _)| *known == emoji) && !picked.contains(&emoji) {
                        picked.push(emoji);
                    }
                }
                picked.truncate(MAX_EMOJIS);
                self.add_value(name, &json!(picked).to_string());
            }
            _ => {}
        }
        true
    }
}
