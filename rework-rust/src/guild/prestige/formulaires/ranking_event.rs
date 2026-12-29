//! `POST /api/dashboard/guilds/{guild_id}/ranked/events`: a while during which
//! points count more (`guild::prestige::events::add`, which gives `guild_id`).
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::t};

use base_database::db::now;
use base_writing::{format::iso_date, sent_values::cut_text};
use entities_progression::ranked_event::{self, RankedEventStatus};
use form_shared::{leave_labels_to_page, name_field_as, refuse, sent_in_camel_case};

const KINDS: [&str; 4] = ["MESSAGE_RUSH", "REACTION_STORM", "VOCAL_TIME", "CUSTOM"];
const KIND_INVALID: &str = "api.ranked_event_type_invalid";
const LONGEST_NAME: usize = 80;
/// By hand: it gives the end.
const MINUTES: &str = "durationMinutes";
const USUAL_MINUTES: f64 = 60.0;
/// From five minutes to a day.
const SHORTEST_MINUTES: f64 = 5.0;
const LONGEST_MINUTES: f64 = 1440.0;
const USUAL_MULTIPLIER: f64 = 2.0;
/// Under 1 an event would quietly take points away; the ceiling keeps the
/// points from inflating.
const HIGHEST_MULTIPLIER: f64 = 10.0;

#[form(schema = ranked_event, fields = [kind, name, multiplier, starts_at, announce_channel_id])]
pub struct RankingEvent;

impl RankingEvent {
    pub const NAME: &'static str = "ranking_event";

    /// The number sent within the limits, `usual` for none or 0.
    fn bring_back(&mut self, name: &str, usual: f64, least: f64, most: f64) {
        let number = self.cleaned::<f64>(name).filter(|number| *number != 0.0);
        let number = number.unwrap_or(usual).clamp(least, most);
        self.add_value(name, &number.to_string());
    }
}

#[async_trait]
impl RuniqueForm for RankingEvent {
    fn customize(form: &mut Forms) {
        form.field(&NumericField::float(MINUTES));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        name_field_as(form, "kind", "type");
        if let Some(kind) = form.field_mut("kind") {
            kind.set_required(true, Some(t(KIND_INVALID).as_ref()));
        }
        for name in ["name", "multiplier", "starts_at"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "kind" => {
                let kind = self.cleaned::<String>(name).unwrap_or_default();
                return KINDS.contains(&kind.as_str())
                    || refuse(&mut self.form, name, KIND_INVALID);
            }
            "name" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut_text(&sent, LONGEST_NAME));
            }
            "multiplier" => {
                self.bring_back(name, USUAL_MULTIPLIER, 1.0, HIGHEST_MULTIPLIER);
            }
            MINUTES => {
                self.bring_back(name, USUAL_MINUTES, SHORTEST_MINUTES, LONGEST_MINUTES);
            }
            "starts_at" if self.cleaned::<NaiveDateTime>(name).is_none() => {
                self.add_value(name, &iso_date(&now()));
            }
            _ => {}
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let starts_at = self.cleaned::<NaiveDateTime>("starts_at");
        let minutes = self.cleaned::<f64>(MINUTES).unwrap_or(USUAL_MINUTES);
        let lasts = TimeDelta::milliseconds((minutes * 60_000.0) as i64);
        // No date can follow a start that far.
        let Some(ends_at) = starts_at.and_then(|start| start.checked_add_signed(lasts)) else {
            let why = t("api.ranked_event_start_invalid").into_owned();
            return Err(StrMap::from([("starts_at".to_string(), why)]));
        };
        let status = if starts_at.is_some_and(|start| start <= now()) {
            RankedEventStatus::Running
        } else {
            RankedEventStatus::Scheduled
        };
        self.add_value("ends_at", &iso_date(&ends_at))
            .add_value("status", status.db_value());
        // Without a name, it takes the one of its kind.
        if self.cleaned::<String>("name").is_none() {
            let kind = self.cleaned::<String>("kind").unwrap_or_default();
            self.add_value("name", &kind);
        }
        Ok(())
    }
}
