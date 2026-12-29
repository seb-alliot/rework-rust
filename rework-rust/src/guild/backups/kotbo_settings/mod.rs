//! Kotbo's own settings of a server, copied and put back (`kotboConfigBackup.ts`).
mod rows;
mod tables;

use std::collections::BTreeMap;

use runique::prelude::serde_json::{Map, Value};
use runique::{prelude::*, utils::aliases::ADb};

use base_database::{data_server::data_server, db::now};
use entities_servers::guild;
use tables::{ONCE, SEVERAL, Table, Whose};

/// The settings, by the name of their table.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct KotboSettings {
    pub guild: Option<Value>,
    pub singletons: BTreeMap<String, Value>,
    pub lists: BTreeMap<String, Vec<Value>>,
}

/// Whether a column of the server's own row is about its subscription, its activation
/// or a state of Kotbo: it never goes back with a copy.
fn stays(column: &str) -> bool {
    const NAMED: [&str; 8] = [
        "id",
        "instanceId",
        "plan",
        "renewalNoticeSentFor",
        "lifecycleRemindersSent",
        "lastLifecycleReminderAt",
        "createdAt",
        "messageLoggingStatus",
    ];
    const STARTS: [&str; 5] = ["activat", "access", "stripe", "billing", "onboarding"];
    NAMED.contains(&column)
        || column == "updatedAt"
        || column.ends_with("BackfillStatus")
        || STARTS.iter().any(|start| column.starts_with(start))
}

fn without_what_stays(row: Value) -> Value {
    let Value::Object(row) = row else {
        return Value::Null;
    };
    let kept: Map<String, Value> = row
        .into_iter()
        .filter(|(column, _)| !stays(column))
        .collect();
    Value::Object(kept)
}

/// The server's own identifier and the one its shared rows are under.
struct Servers<'a> {
    own: &'a str,
    shared: String,
}

impl<'a> Servers<'a> {
    async fn of(db: &ADb, guild_id: &'a str) -> Self {
        Self {
            own: guild_id,
            shared: data_server(db, guild_id).await,
        }
    }

    fn whose(&self, table: &Table) -> &str {
        match table.whose {
            Whose::Own => self.own,
            Whose::Shared => &self.shared,
        }
    }
}

/// The settings of the server as they are now.
pub async fn read(db: &ADb, guild_id: &str) -> Result<KotboSettings, DbErr> {
    let servers = Servers::of(db, guild_id).await;
    let row = guild::Entity::find_by_id(guild_id)
        .into_json()
        .one(db)
        .await?;
    let mut settings = KotboSettings {
        guild: row.map(|row| without_what_stays(rows::kept::<guild::Entity>(row))),
        ..KotboSettings::default()
    };
    for table in ONCE {
        let rows = (table.read)(db, servers.whose(table)).await?;
        if let Some(row) = rows.into_iter().next() {
            settings.singletons.insert(table.name.to_string(), row);
        }
    }
    for table in SEVERAL {
        let rows = (table.read)(db, servers.whose(table)).await?;
        if !rows.is_empty() {
            settings.lists.insert(table.name.to_string(), rows);
        }
    }
    Ok(settings)
}

/// Puts the settings back; what was added since stays. A row that can't be written
/// doesn't stop the others. Only for a copy made of this same server.
pub async fn put_back(db: &ADb, guild_id: &str, mut settings: KotboSettings) -> (usize, usize) {
    let servers = Servers::of(db, guild_id).await;
    let (mut done, mut failed) = (0, 0);
    let mut count = |name: &str, written: Result<(), DbErr>| match written {
        Ok(()) => done += 1,
        Err(error) => {
            failed += 1;
            tracing::warn!(%error, guild_id, table = name, "réglage non restauré");
        }
    };
    if let Some(row) = settings.guild.take() {
        count("Guild", put_server_back(db, guild_id, row).await);
    }
    for table in ONCE {
        if let Some(row) = settings.singletons.remove(table.name) {
            let written = (table.write)(db, servers.whose(table), row).await;
            count(table.name, written);
        }
    }
    for table in SEVERAL {
        for row in settings.lists.remove(table.name).unwrap_or_default() {
            let written = (table.write)(db, servers.whose(table), row).await;
            count(table.name, written);
        }
    }
    (done, failed)
}

async fn put_server_back(db: &ADb, guild_id: &str, row: Value) -> Result<(), DbErr> {
    let mut row: guild::ActiveModel = rows::changed(without_what_stays(row))?;
    row.updated_at = Set(now());
    guild::Entity::update_many()
        .set(row)
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}
