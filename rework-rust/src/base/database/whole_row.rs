//! A row of the database as the bot writes it when it answers with all of it:
//! each column under its own name, the dates as a browser writes them.
use runique::sea_orm::{
    IdenStatic, IntoActiveModel, Iterable, Value as Stored, sea_query::OptionEnum,
};
use runique::{
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use base_writing::format::iso_date;

/// Every column of `row`, in JSON.
pub fn whole_row<M: ModelTrait>(row: &M) -> Value {
    let columns = <M::Entity as EntityTrait>::Column::iter();
    let fields: Map<String, Value> = columns
        .map(|column| (column.as_str().to_string(), row_as_json(row.get(column))))
        .collect();
    Value::Object(fields)
}

/// `row` with `changes`, a column by its name in the database: it writes those
/// columns and no other. An error when a value isn't one of its column.
pub fn changed_row<M>(
    row: &M,
    changes: &Map<String, Value>,
) -> serde_json::Result<<M::Entity as EntityTrait>::ActiveModel>
where
    M: ModelTrait
        + IntoActiveModel<<M::Entity as EntityTrait>::ActiveModel>
        + Serialize
        + DeserializeOwned,
{
    let columns: Vec<_> = <M::Entity as EntityTrait>::Column::iter()
        .filter(|column| changes.contains_key(column.as_str()))
        .collect();
    let mut whole = serde_json::to_value(row)?;
    for column in &columns {
        // The database says `alertChannelId` where the row says `alert_channel_id`.
        let mut name = String::new();
        for letter in column.as_str().chars() {
            if letter.is_ascii_uppercase() {
                name.push('_');
            }
            name.push(letter.to_ascii_lowercase());
        }
        whole[name] = changes[column.as_str()].clone();
    }
    let mut row = serde_json::from_value::<M>(whole)?.into_active_model();
    for column in columns {
        row.reset(column);
    }
    Ok(row)
}

fn row_as_json(stored: Stored) -> Value {
    match stored {
        Stored::Bool(value) => value.into(),
        Stored::Int(value) => value.into(),
        Stored::BigInt(value) => value.into(),
        Stored::Float(value) => value.into(),
        Stored::Double(value) => value.into(),
        Stored::String(value) => value.into(),
        Stored::Enum(OptionEnum::Some(value)) => json!(value.value),
        Stored::Enum(OptionEnum::None(_)) => Value::Null,
        Stored::Json(value) => value.map_or(Value::Null, |value| *value),
        Stored::ChronoDateTime(date) => date.as_ref().map(iso_date).into(),
        // The bot reads a list never written as an empty one.
        Stored::Array(_, values) => {
            let values = values.map(|values| *values).unwrap_or_default();
            Value::Array(values.into_iter().map(row_as_json).collect())
        }
        other => {
            tracing::error!(?other, "type de colonne sans équivalent JSON");
            Value::Null
        }
    }
}
