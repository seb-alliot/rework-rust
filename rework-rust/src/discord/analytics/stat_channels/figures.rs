//! The numbers of a server, each looked for once and only if a name shows it. `None`: nobody
//! can tell it now.
use runique::{chrono::TimeDelta, prelude::*, tokio::sync::OnceCell};

use base_discord::server_content::server::{self, Server, kind};
use base_redis::{
    member_directory::{self, Live},
    role_sizes,
};
use discord_shared::voices::voice;
use entities_servers::member_profile::Entity;
use guild_core::network::data_server;
use guild_stat_channels::words::Figure;

pub struct Figures<'a> {
    engine: &'a AEngine,
    server: &'a Server,
    /// What the TypeScript bot keeps in Redis of who is there.
    live: OnceCell<Live>,
    known: HashMap<Figure, Option<i64>>,
}

impl<'a> Figures<'a> {
    pub fn of(engine: &'a AEngine, server: &'a Server) -> Self {
        Self {
            engine,
            server,
            live: OnceCell::new(),
            known: HashMap::new(),
        }
    }

    pub async fn read(&mut self, figure: &Figure) -> Option<i64> {
        if let Some(known) = self.known.get(figure) {
            return *known;
        }
        let read = self.look_for(figure).await;
        self.known.insert(figure.clone(), read);
        read
    }

    async fn look_for(&self, figure: &Figure) -> Option<i64> {
        let server = self.server;
        match figure {
            Figure::Members => server.member_count,
            Figure::Humans => Some(server.member_count? - self.bots().await?),
            Figure::Bots => self.bots().await,
            Figure::Online => self.online().await,
            Figure::Voice => self.in_voice().await,
            Figure::Channels => Some(as_number(server.channels.len())),
            Figure::Categories => {
                let categories = server.channels.iter();
                let categories = categories.filter(|channel| channel.kind == kind::CATEGORY);
                Some(as_number(categories.count()))
            }
            Figure::Boosts => Some(server.boost_count.unwrap_or(0)),
            Figure::Activity => self.active_lately().await,
            Figure::OfRole(role_id) => self.with_role(role_id).await,
            Figure::Nothing => Some(0),
        }
    }

    /// `None` while nothing is known of the server. The bot itself is always among the
    /// bots it writes: without any, nothing was written.
    async fn live(&self) -> Option<&Live> {
        let read = || member_directory::live(self.engine, self.server.id());
        let live = self.live.get_or_init(read).await;
        (!live.bots.is_empty()).then_some(live)
    }

    /// Redis only holds the bots met since the start: unless it says it has everybody, the
    /// members are asked of Discord.
    async fn bots(&self) -> Option<i64> {
        let guild_id = self.server.id();
        let in_redis = self.live().await.map(|live| as_number(live.bots.len()));
        if in_redis.is_some() && member_directory::knows_everyone(self.engine, guild_id).await {
            return in_redis;
        }
        match server::all_members(guild_id).await {
            Ok(members) => {
                let bots = members.iter().filter(|member| member.user.bot);
                Some(as_number(bots.count()))
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres illisibles pour compter les bots");
                in_redis
            }
        }
    }

    /// Without Redis, what Discord estimates.
    async fn online(&self) -> Option<i64> {
        match self.live().await {
            Some(live) => Some(as_number(live.presences.len())),
            None => self.server.presence_count,
        }
    }

    async fn in_voice(&self) -> Option<i64> {
        let guild_id = self.server.id();
        if voice::is_known(guild_id) {
            let places = voice::kept(|id| id == guild_id);
            return Some(as_number(places.values().map(HashMap::len).sum()));
        }
        let live = self.live().await?;
        Some(as_number(live.in_voice.len()))
    }

    async fn with_role(&self, role_id: &str) -> Option<i64> {
        let guild_id = self.server.id();
        // Everybody has it, and Discord doesn't count it.
        if role_id == guild_id {
            return self.server.member_count;
        }
        match role_sizes::of_server(self.engine, guild_id).await {
            Ok(sizes) => Some(sizes.get(role_id).copied().unwrap_or(0)),
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres par rôle illisibles");
                None
            }
        }
    }

    async fn active_lately(&self) -> Option<i64> {
        let (db, guild_id) = (&self.engine.db, self.server.id());
        let data_id = data_server(db, guild_id).await;
        let since = Utc::now().naive_utc() - TimeDelta::days(1);
        let seen = search!(Entity => GuildId eq data_id, LastSeenAt gte since)
            .count(db)
            .await;
        match seen {
            Ok(seen) => i64::try_from(seen).ok(),
            Err(error) => {
                tracing::warn!(%error, guild_id, "membres actifs illisibles");
                None
            }
        }
    }
}

fn as_number(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}
