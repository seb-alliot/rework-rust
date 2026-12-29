//! A row of any table, as a copy keeps it: under the names of its columns, its dates
//! as a browser writes them and its bytes in base64, as the bot does.
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::prelude::serde_json::{self, Map, Value, json};
use runique::sea_orm::{ColumnType, IdenStatic, IntoActiveModel, Iterable, TryIntoModel};
use runique::{prelude::*, utils::aliases::ADb};
use serde::de::DeserializeOwned;

use base_database::db::create_or_change;
use base_writing::{format::iso_date, sent_values::date};

/// The rows of the server.
pub(super) async fn read<E: EntityTrait>(
    db: &ADb,
    server: E::Column,
    guild_id: &str,
) -> Result<Vec<Value>, DbErr> {
    let rows = E::find()
        .filter(server.eq(guild_id))
        .into_json()
        .all(db)
        .await?;
    Ok(rows.into_iter().map(kept::<E>).collect())
}

/// A row read from the database, as a copy keeps it.
pub(super) fn kept<E: EntityTrait>(mut row: Value) -> Value {
    for column in E::Column::iter() {
        let Some(value) = row.get_mut(column.as_str()) else {
            continue;
        };
        match column.def().get_column_type() {
            ColumnType::DateTime | ColumnType::Timestamp => {
                let read = serde_json::from_value::<Option<NaiveDateTime>>(value.take());
                *value = json!(read.ok().flatten().as_ref().map(iso_date));
            }
            ColumnType::Blob => {
                let bytes = serde_json::from_value::<Option<Vec<u8>>>(value.take());
                *value = json!(bytes.ok().flatten().map(|bytes| STANDARD.encode(bytes)));
            }
            _ => {}
        }
    }
    row
}

/// Writes a row a copy kept for `server`, over the one with the same `key`.
pub(super) async fn write<A>(
    db: &ADb,
    (server, guild_id): (<A::Entity as EntityTrait>::Column, &str),
    key: <A::Entity as EntityTrait>::Column,
    row: Value,
) -> Result<(), DbErr>
where
    A: ActiveModelBehavior + TryIntoModel<<A::Entity as EntityTrait>::Model> + Send,
    <A::Entity as EntityTrait>::Model: IntoActiveModel<A> + Serialize + DeserializeOwned,
{
    let mut row = changed::<A>(row)?;
    row.set(server, guild_id.into());
    if key.as_str() == server.as_str() {
        // The only row of the server keeps the identifier it has there.
        for column in <A::Entity as EntityTrait>::Column::iter() {
            if column.as_str() == "id" {
                row.not_set(column);
            }
        }
    }
    create_or_change(db, row, &[key]).await?;
    Ok(())
}

/// The change a kept row makes: a column it doesn't have, added since, stays as it is.
pub(super) fn changed<A>(row: Value) -> Result<A, DbErr>
where
    A: ActiveModelTrait + TryIntoModel<<A::Entity as EntityTrait>::Model>,
    <A::Entity as EntityTrait>::Model: IntoActiveModel<A> + Serialize + DeserializeOwned,
{
    let Value::Object(mut kept) = row else {
        return Err(DbErr::Json(
            "une ligne sauvegardée est un objet".to_string(),
        ));
    };
    let mut fields = Map::new();
    let mut missing = Vec::new();
    for column in <A::Entity as EntityTrait>::Column::iter() {
        let definition = column.def();
        let kind = definition.get_column_type();
        let value = match kept.remove(column.as_str()) {
            Some(value) => as_in_database(kind, value),
            None => {
                missing.push(column);
                if definition.is_null() {
                    Value::Null
                } else {
                    any_value(kind)
                }
            }
        };
        fields.insert(column.json_key().to_string(), value);
    }
    let mut row = A::from_json(Value::Object(fields))?;
    for column in missing {
        row.not_set(column);
    }
    Ok(row)
}

fn as_in_database(kind: &ColumnType, value: Value) -> Value {
    match kind {
        ColumnType::DateTime | ColumnType::Timestamp => json!(date(&value)),
        ColumnType::Blob => {
            let bytes = value.as_str().and_then(|text| STANDARD.decode(text).ok());
            json!(bytes)
        }
        _ => value,
    }
}

/// Something of the right kind for a column that won't be written: the row is read as
/// a whole.
fn any_value(kind: &ColumnType) -> Value {
    match kind {
        ColumnType::Boolean => json!(false),
        ColumnType::TinyInteger
        | ColumnType::SmallInteger
        | ColumnType::Integer
        | ColumnType::BigInteger
        | ColumnType::Float
        | ColumnType::Double => json!(0),
        ColumnType::DateTime | ColumnType::Timestamp => json!(NaiveDateTime::default()),
        ColumnType::Blob | ColumnType::Array(_) => json!([]),
        ColumnType::Json | ColumnType::JsonBinary => Value::Null,
        ColumnType::Enum { variants, .. } => {
            json!(variants.first().map(|variant| variant.inner()))
        }
        _ => json!(""),
    }
}
