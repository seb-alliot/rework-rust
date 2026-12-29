//! Who the lines of a ranking are about, and the experience they give.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::sources::{ExternalMember, Standing};
use base_discord::server_content::server::{self, Member};
use base_writing::{
    format::is_discord_id,
    sent_values::{is_truthy, leading_number},
};
use entities_servers::member_profile::{Column as Profile, Entity as Profiles};
use guild_progression::levels::{Curve, xp::HIGHEST_XP};

/// A line that can't be imported, and why.
#[derive(Serialize)]
pub struct RefusedRow {
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub reason: String,
}

impl RefusedRow {
    fn unnamed(why: &str) -> Self {
        Self {
            username: None,
            display_name: None,
            reason: t(why).into_owned(),
        }
    }
}

/// A line that makes sense, whoever it is about.
pub struct Row {
    user_id: Option<String>,
    username: Option<String>,
    display_name: Option<String>,
    standing: Standing,
}

impl From<&ExternalMember> for Row {
    fn from(member: &ExternalMember) -> Self {
        Self {
            user_id: Some(member.user_id.clone()),
            username: None,
            display_name: None,
            standing: match member.standing {
                Standing::Level { level, progress } => Standing::Level { level, progress },
                Standing::Xp(xp) => Standing::Xp(xp),
            },
        }
    }
}

impl Row {
    /// `{ username, display_name, user_id, level, xp }`, as files and captures give it.
    pub fn sent(line: &Value) -> Result<Self, RefusedRow> {
        if !line.is_object() && !line.is_array() {
            return Err(RefusedRow::unnamed("api.level_import_row_invalid"));
        }
        let username = name_in(&line["username"]);
        let display_name = name_in(&line["display_name"]).or_else(|| name_in(&line["displayName"]));
        // Safer than a name, when it is there.
        let user_id = line.get("user_id").filter(|id| !id.is_null());
        let user_id = user_id.or_else(|| line.get("userId"));
        let user_id = user_id
            .and_then(Value::as_str)
            .filter(|id| is_discord_id(id));
        if username.is_none() && display_name.is_none() && user_id.is_none() {
            return Err(RefusedRow::unnamed("api.level_import_name_missing"));
        }
        let standing = match (whole_number(&line["xp"]), whole_number(&line["level"])) {
            (Some(xp), _) => Standing::Xp(xp),
            (None, Some(level)) => Standing::Level {
                level,
                progress: 0.0,
            },
            (None, None) => {
                return Err(RefusedRow {
                    username,
                    display_name,
                    reason: t("api.level_import_value_missing").into_owned(),
                });
            }
        };
        Ok(Self {
            user_id: user_id.map(str::to_string),
            username,
            display_name,
            standing,
        })
    }

    /// The experience it gives on the curve of the server, which the level is
    /// always found from.
    fn xp(&self, curve: &Curve) -> i64 {
        let xp = match self.standing {
            Standing::Xp(xp) => xp,
            Standing::Level { level, progress } => {
                let level = level.max(0.0) as i64;
                let floor = curve.xp_for(level - 1) as f64;
                let next = curve.xp_for(level) as f64;
                floor + (progress * (next - floor - 1.0).max(0.0)).floor()
            }
        };
        xp.floor().clamp(0.0, HIGHEST_XP as f64) as i64
    }
}

/// A name, whatever it is written as; nothing for an empty one.
fn name_in(value: &Value) -> Option<String> {
    is_truthy(value).then(|| match value {
        Value::String(name) => name.clone(),
        other => other.to_string(),
    })
}

/// A number, or the whole one a text starts with.
fn whole_number(value: &Value) -> Option<f64> {
    match value {
        Value::String(text) => leading_number(text).map(|number| number as f64),
        other => other.as_f64(),
    }
}

/// What an import gives a member.
pub struct Imported {
    pub user_id: String,
    pub xp: i64,
    pub level: i64,
}

/// The lines, once each is given to a member.
#[derive(Default)]
pub struct Matched {
    pub imported: Vec<Imported>,
    pub refused: Vec<RefusedRow>,
    /// The members who left the server: a ranking keeps them.
    pub left: usize,
}

/// The members of a server by all their names.
pub struct Identities {
    by_name: HashMap<String, String>,
    /// Empty when Discord doesn't answer: nobody then counts as gone.
    present: HashSet<String>,
}

impl Identities {
    pub async fn read(db: &ADb, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        type Names = (
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let profiles = Profiles::find()
            .select_only()
            .columns([
                Profile::UserId,
                Profile::Username,
                Profile::DisplayName,
                Profile::GlobalName,
                Profile::UserTag,
            ])
            .filter(Profile::GuildId.eq(data_id))
            .into_tuple::<Names>()
            .all(db);
        let (profiles, members) = tokio::join!(profiles, server::all_members(guild_id));
        let mut identities = Self {
            by_name: HashMap::new(),
            present: HashSet::new(),
        };
        for (user_id, username, display_name, global_name, tag) in profiles? {
            for name in [username, display_name, global_name, tag].iter().flatten() {
                identities.add(name, &user_id);
            }
        }
        match members {
            // After the profiles: what Discord says now wins.
            Ok(members) => members
                .iter()
                .for_each(|member| identities.add_member(member)),
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres illisibles, import d'après les profils connus");
            }
        }
        Ok(identities)
    }

    fn add_member(&mut self, member: &Member) {
        let user_id = member.id();
        let tag = member.user.tag();
        let names = [
            Some(member.user.username.as_str()),
            member.nick.as_deref(),
            Some(member.shown_name()),
            Some(tag.as_str()),
        ];
        for name in names.into_iter().flatten() {
            self.add(name, user_id);
        }
        self.present.insert(user_id.to_string());
    }

    fn add(&mut self, name: &str, user_id: &str) {
        if !name.is_empty() {
            self.by_name.insert(plain(name), user_id.to_string());
        }
    }

    fn named(&self, name: Option<&str>) -> Option<&str> {
        self.by_name.get(&plain(name?)).map(String::as_str)
    }

    /// Gives each line to its member, by identifier first, then by name.
    pub fn matched(&self, rows: Vec<Row>, curve: &Curve) -> Matched {
        let mut matched = Matched::default();
        for row in rows {
            let is_gone = |id: &str| !self.present.is_empty() && !self.present.contains(id);
            if row.user_id.as_deref().is_some_and(is_gone) {
                matched.left += 1;
                continue;
            }
            let user_id = row
                .user_id
                .as_deref()
                .or_else(|| self.named(row.username.as_deref()))
                .or_else(|| self.named(row.display_name.as_deref()));
            let Some(user_id) = user_id else {
                matched.refused.push(RefusedRow {
                    username: row.username,
                    display_name: row.display_name,
                    reason: t("api.level_import_member_unknown").into_owned(),
                });
                continue;
            };
            let xp = row.xp(curve);
            matched.imported.push(Imported {
                user_id: user_id.to_string(),
                xp,
                level: curve.level_of(xp),
            });
        }
        matched
    }
}

/// A name as the lines are compared: without its case, nor the `@` before it.
fn plain(name: &str) -> String {
    let name = name.to_lowercase();
    name.strip_prefix('@').unwrap_or(&name).trim().to_string()
}
