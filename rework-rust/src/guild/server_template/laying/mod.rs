//! Lays a server out: the roles first, then the channels they open, then the modules.
//! What is made or taken is written down at once, and what a channel serves in Kotbo with
//! it: a setup stopped half-way is taken up without making anything twice.
mod access;
mod captcha;
mod community;
mod counters;
mod making;
mod modules;
mod roles;
mod rules;
mod staff;
mod tickets;
mod trap;
mod voice;
mod welcome;

use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, t, tf},
};

use crate::{
    discord_server_not_found,
    known_ids::{self, KnownIds, remember_all},
    member_access, missing_permissions,
    plan::needed_permissions,
    told,
};
use base_discord::{
    DiscordError,
    rights::reach::BotReach,
    server_content::server::{self, Server},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_protection::raid_protection_config as raid;
use entities_servers::guild;
use guild_core::save;
use rules::Rules;

pub struct Asked {
    pub guild_id: String,
    pub lang: Lang,
    /// For Discord's own journal.
    pub reason: String,
    pub selection: Vec<&'static str>,
    /// What the staff pointed out as already there, by its key in the plan.
    pub taken: KnownIds,
}

/// A channel or a role of the plan, now on the server.
#[derive(Clone, Serialize)]
pub struct Item {
    pub key: &'static str,
    pub id: String,
    pub name: String,
    /// Made now, or already there.
    pub created: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Laid {
    pub items: Vec<Item>,
    /// Turned on.
    pub modules: Vec<&'static str>,
    /// Written on, but closed by the plan of the server until it is paid for.
    pub prepared_modules: Vec<&'static str>,
    /// What couldn't be done without stopping the rest.
    pub warnings: Vec<String>,
    pub panel_sent: bool,
    /// Why it stopped half-way.
    #[serde(skip)]
    pub interrupted: Option<String>,
}

/// What the server already uses, and that is taken as it is.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    staff_announcement_channel_id: Option<String>,
    log_channel_id: Option<String>,
    economy_channel_id: Option<String>,
    regulation_channel_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    base_staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
    ticket_category_id: Option<String>,
    ticket_channel_id: Option<String>,
    ticket_log_channel_id: Option<String>,
    temp_voice_channel_id: Option<String>,
    temp_voice_category_id: Option<String>,
    honeypot_channel_id: Option<String>,
    auto_thread_channels: Option<Vec<String>>,
    stats_config: Option<Value>,
    server_template_refs: Option<Value>,
}

#[derive(Default, DerivePartialModel)]
#[sea_orm(entity = "raid::Entity")]
struct Captcha {
    captcha_unverified_role_id: Option<String>,
    captcha_channel_id: Option<String>,
    captcha_voice_channel_id: Option<String>,
}

struct Laying<'a> {
    engine: &'a AEngine,
    asked: Asked,
    known: KnownIds,
    settings: Settings,
    captcha: Captcha,
    bot_id: String,
    /// The roles the channels open to, once made.
    member_role: Option<String>,
    unverified_role: Option<String>,
    staff_role: Option<String>,
    laid: Laid,
}

pub async fn lay_out(engine: &AEngine, asked: Asked) -> Laid {
    let guild_id = asked.guild_id.clone();
    let (mut laid, done) = match Laying::start(engine, asked).await {
        Ok(mut laying) => {
            let done = laying.all().await;
            (laying.laid, done)
        }
        Err(why) => (Laid::default(), Err(why)),
    };
    forget_server_at_once(engine, &guild_id).await;
    if let Err(why) = done {
        let why = told(why);
        tracing::error!(%why, guild_id, "mise en place du serveur interrompue");
        laid.interrupted = Some(why);
    }
    laid
}

impl<'a> Laying<'a> {
    async fn start(engine: &'a AEngine, asked: Asked) -> Result<Self, Failure> {
        let db = &engine.db;
        let guild_id = asked.guild_id.as_str();
        let settings = guild::Entity::find_by_id(guild_id).into_partial_model::<Settings>();
        let captcha = raid::Entity::find_by_id(guild_id).into_partial_model::<Captcha>();
        let (settings, captcha) = tokio::try_join!(settings.one(db), captcha.one(db))?;
        let settings = settings.ok_or_else(discord_server_not_found)?;
        // What the staff just pointed out comes before what was known.
        let mut known = known_ids::read(settings.server_template_refs.as_ref());
        known.extend(asked.taken.clone());
        remember_all(db, guild_id, &asked.taken).await?;
        Ok(Self {
            known,
            settings,
            captcha: captcha.unwrap_or_default(),
            bot_id: server::bot_id().await?,
            engine,
            asked,
            member_role: None,
            unverified_role: None,
            staff_role: None,
            laid: Laid::default(),
        })
    }

    async fn all(&mut self) -> Result<(), Failure> {
        self.check_still_allowed().await?;
        self.make_roles().await?;
        self.make_trap().await?;
        self.make_staff_channels().await?;
        self.make_captcha().await?;
        self.make_tickets().await?;
        self.make_welcome().await?;
        self.make_fun_channels().await?;
        self.make_text_channels().await?;
        self.make_counters().await?;
        self.make_bot_channels().await?;
        self.make_voice_channels().await?;
        self.close_what_was_there().await?;
        self.choose_arrival_role().await?;
        // After the channels: levels told before theirs exists would go anywhere.
        self.turn_modules_on().await?;
        self.let_members_in().await
    }

    /// Those already there when the channels were closed would see an empty server: the
    /// role is given to a newcomer only.
    async fn let_members_in(&mut self) -> Result<(), Failure> {
        let Some(role_id) = self.member_role.clone() else {
            return Ok(());
        };
        let db = &self.engine.db;
        let (guild_id, lang) = (self.guild_id(), self.asked.lang);
        let warning = member_access::give_to_all(db, guild_id, &role_id, lang).await?;
        self.laid.warnings.extend(warning);
        let server = server::server(self.guild_id()).await?;
        if (*server).as_ref().is_some_and(is_community) {
            let warning = t("api.server_template_warn_community").into_owned();
            self.laid.warnings.push(warning);
        }
        Ok(())
    }

    fn guild_id(&self) -> &str {
        &self.asked.guild_id
    }

    fn has(&self, key: &str) -> bool {
        self.asked.selection.contains(&key)
    }

    fn rules(&self) -> Rules<'_> {
        Rules {
            guild_id: &self.asked.guild_id,
            bot_id: &self.bot_id,
            member: self.member_role.as_deref(),
            unverified: self.unverified_role.as_deref(),
            staff: self.staff_role.as_deref(),
        }
    }

    /// Wires what was made: these settings of the server.
    async fn save(&self, changes: guild::ActiveModel) -> Result<(), DbErr> {
        save(&self.engine.db, self.guild_id(), changes).await?;
        Ok(())
    }

    /// The bot may be put out, or lose its permissions, while it works.
    async fn check_still_allowed(&self) -> Result<(), Failure> {
        let broken = |why: &str| Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, why);
        let reach = match BotReach::on(self.guild_id()).await {
            Err(DiscordError::Refused(404)) => {
                return Err(broken(&t("api.server_template_bot_gone")));
            }
            reach => reach?,
        };
        let missing = missing_permissions(&reach, &needed_permissions(&self.asked.selection));
        if missing.is_empty() {
            return Ok(());
        }
        let key = "api.server_template_permission_lost";
        let why = tf(key, &[missing.join(", ")]);
        Err(broken(&why))
    }
}

fn is_community(server: &Server) -> bool {
    let mut features = server.protection.features.iter();
    features.any(|feature| feature == "COMMUNITY")
}
