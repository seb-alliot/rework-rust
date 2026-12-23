//! A row of the database as the bot writes it when it answers with all of it:
//! each column under its own name, the dates as a browser writes them.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;
use sea_orm::{IdenStatic, Iterable, Value as Stored, sea_query::OptionEnum};

use super::format::iso_date;

/// Every column of `row`, in JSON.
pub fn whole_row<M: ModelTrait>(row: &M) -> Value {
    let columns = <M::Entity as EntityTrait>::Column::iter();
    let fields: Map<String, Value> = columns
        .map(|column| (column.as_str().to_string(), shown(row.get(column))))
        .collect();
    Value::Object(fields)
}

fn shown(stored: Stored) -> Value {
    match stored {
        Stored::Bool(value) => json!(value),
        Stored::Int(value) => json!(value),
        Stored::BigInt(value) => json!(value),
        Stored::Float(value) => json!(value),
        Stored::Double(value) => json!(value),
        Stored::String(value) => json!(value),
        Stored::Enum(OptionEnum::Some(value)) => json!(value.value),
        Stored::Enum(OptionEnum::None(_)) => Value::Null,
        Stored::Json(value) => value.map_or(Value::Null, |value| *value),
        Stored::ChronoDateTime(date) => json!(date.as_ref().map(iso_date)),
        // The bot reads a list never written as an empty one.
        Stored::Array(_, values) => {
            let values = values.map(|values| *values).unwrap_or_default();
            Value::Array(values.into_iter().map(shown).collect())
        }
        other => {
            tracing::error!(?other, "type de colonne sans équivalent JSON");
            Value::Null
        }
    }
}
