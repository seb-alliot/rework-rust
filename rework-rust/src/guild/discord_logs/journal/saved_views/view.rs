//! What a saved view holds, and what is accepted in it.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::chrono::NaiveDate;
use runique::{prelude::*, translation::t};

use super::{
    super::{LONGEST_VALUE, MOST_VALUES, is_identifier},
    LINK, PRIVATE, invalid,
};
use base_web::response::Failure;
use base_writing::{
    format::IsoDate,
    sent_values::{date_in, length},
};
use entities_settings::log_saved_view::{ActiveModel, Model};

const LONGEST_NAME: usize = 60;
const LONGEST_PRESET: usize = 40;
const TOKEN_BYTES: usize = 18;

const VISIBILITIES: [&str; 3] = [PRIVATE, "team", LINK];
/// The bot only takes the first two: the page also keeps the views of the others.
const SOURCES: [&str; 4] = ["staff", "discord", "audit", "automod"];
const PERIODS: [&str; 4] = ["7", "30", "90", "custom"];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFilters {
    pub who: Vec<String>,
    pub module: Vec<String>,
    pub channel: Vec<String>,
    pub q: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedPeriod {
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// What a view keeps.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewView {
    pub name: String,
    pub visibility: String,
    pub source: String,
    pub preset: String,
    pub filters: SavedFilters,
    pub period: SavedPeriod,
    pub day: Option<String>,
}

/// The fields sent alone change.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ViewChanges {
    pub name: Option<String>,
    pub visibility: Option<String>,
    pub source: Option<String>,
    pub preset: Option<String>,
    pub filters: Option<SavedFilters>,
    pub period: Option<SavedPeriod>,
    #[serde(deserialize_with = "sent_day")]
    pub day: Option<Option<String>>,
}

/// A day sent as `null` takes away the one kept.
fn sent_day<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(field).map(Some)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: String,
    pub name: String,
    pub visibility: String,
    pub owner_id: String,
    pub owner_name: String,
    pub share_token: Option<String>,
    pub source: String,
    pub preset: String,
    pub filters: SavedFilters,
    pub period: SavedPeriod,
    pub day: Option<String>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

impl From<Model> for SavedView {
    fn from(row: Model) -> Self {
        Self {
            filters: serde_json::from_value(row.filters).unwrap_or_default(),
            period: serde_json::from_value(row.period).unwrap_or_default(),
            created_at: IsoDate(row.created_at),
            updated_at: IsoDate(row.updated_at),
            id: row.id,
            name: row.name,
            visibility: row.visibility,
            owner_id: row.owner_id,
            owner_name: row.owner_name,
            share_token: row.share_token,
            source: row.source,
            preset: row.preset,
            day: row.day,
        }
    }
}

fn is_short_list(values: &[String]) -> bool {
    values.len() <= MOST_VALUES && values.iter().all(|value| length(value) <= LONGEST_VALUE)
}

impl NewView {
    pub(super) fn is_valid(&self) -> bool {
        let filters = &self.filters;
        let dates = [&self.period.from, &self.period.to];
        let mut dates = dates.into_iter().flatten();
        let day = self.day.as_deref();
        (1..=LONGEST_NAME).contains(&length(self.name.trim()))
            && VISIBILITIES.contains(&self.visibility.as_str())
            && SOURCES.contains(&self.source.as_str())
            && length(&self.preset) <= LONGEST_PRESET
            && is_short_list(&filters.who)
            && is_short_list(&filters.module)
            && is_short_list(&filters.channel)
            && filters.channel.iter().all(|id| is_identifier(id))
            && length(&filters.q) <= LONGEST_VALUE
            && PERIODS.contains(&self.period.preset.as_str())
            && dates.all(|date| date_in(date).is_some())
            && day.is_none_or(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok())
    }

    /// The view `row`, once changed.
    pub(super) fn changed(row: Model, changes: ViewChanges) -> Self {
        let kept = SavedView::from(row);
        Self {
            name: changes.name.unwrap_or(kept.name),
            visibility: changes.visibility.unwrap_or(kept.visibility),
            source: changes.source.unwrap_or(kept.source),
            preset: changes.preset.unwrap_or(kept.preset),
            filters: changes.filters.unwrap_or(kept.filters),
            period: changes.period.unwrap_or(kept.period),
            day: changes.day.unwrap_or(kept.day),
        }
    }

    /// `token`: that of the link the view already has.
    pub(super) fn row(self, token: Option<String>) -> Result<ActiveModel, Failure> {
        let is_linked = self.visibility == LINK;
        let token = match token.filter(|_| is_linked) {
            None if is_linked => Some(new_token()?),
            token => token,
        };
        let json = |value: Result<_, _>| value.map_err(|_| invalid());
        Ok(ActiveModel {
            name: Set(self.name.trim().to_string()),
            visibility: Set(self.visibility),
            share_token: Set(token),
            source: Set(self.source),
            preset: Set(self.preset.trim().to_string()),
            filters: Set(json(serde_json::to_value(&self.filters))?),
            period: Set(json(serde_json::to_value(&self.period))?),
            day: Set(self.day),
            ..Default::default()
        })
    }
}

fn new_token() -> Result<String, Failure> {
    let mut drawn = [0; TOKEN_BYTES];
    getrandom::fill(&mut drawn).map_err(|why| {
        tracing::error!(%why, "tirage du jeton d'une vue des journaux impossible");
        Failure::refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            &t("api.logs_view_failed"),
        )
    })?;
    Ok(URL_SAFE_NO_PAD.encode(drawn))
}
