//! Every thirty days without their word, the owner receives in private who reads the cases.
// Bot: wellbeingAccessPolicy.ts, `accessReviewMessage`.
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Message},
    server_content::{
        emojis::Emojis,
        server::{self, Server},
    },
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    server::servers::{is_still_served, runs},
};
use entities_support::wellbeing_config as config;
use guild_core::language;
use guild_wellbeing::{alerts, listed};
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition, translation::Lang};

use crate::WELLBEING;

const EVERY: TimeDelta = TimeDelta::days(30);

pub async fn ask(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let since = now() - EVERY;
    let (reviewed, sent) = (
        config::Column::AccessReviewedAt,
        config::Column::AccessReviewSentAt,
    );
    let never_reviewed = Condition::all()
        .add(reviewed.is_null())
        .add(config::Column::CreatedAt.lte(since));
    let due = search!(config::Entity => Enabled eq true)
        .filter(
            Condition::any()
                .add(reviewed.lte(since))
                .add(never_reviewed),
        )
        .filter(Condition::any().add(sent.is_null()).add(sent.lte(since)))
        .all(db)
        .await?;
    for cell in due {
        let guild_id = cell.guild_id.as_str();
        if !is_still_served(guild_id).await || !runs(engine, guild_id, WELLBEING).await? {
            continue;
        }
        let server = server::server(guild_id).await?;
        let Some(server) = &*server else {
            continue;
        };
        let lang = language::spoken_on(db, guild_id).await;
        let text = Review { server, lang }.of(&cell).await?;
        let sent_from = alerts::sent_from(db, guild_id).await;
        let told = messages::tell(server.owner_id(), Message::text(text), &sent_from).await;
        if let Err(refusal) = told {
            tracing::warn!(%refusal, guild_id, "revue des accès non remise au propriétaire");
        }
        // Even when it couldn't be told: it doesn't leave again every hour.
        config::Entity::update_many()
            .col_expr(sent, Expr::value(now()))
            .filter(config::Column::GuildId.eq(guild_id))
            .exec(db)
            .await?;
    }
    Ok(())
}

struct Review<'a> {
    server: &'a Server,
    lang: Lang,
}

impl Review<'_> {
    fn said(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(
            self.lang,
            &format!("y5_wellbeingAccessPolicy_{name}"),
            values,
        )
    }

    async fn of(&self, cell: &config::Model) -> Result<String, Failed> {
        let team = self.group("team_heading", &cell.team_user_ids, &cell.team_role_ids);
        let (heads, head_roles) = (&cell.director_user_ids, &cell.director_role_ids);
        let directors = self.group("director_heading", heads, head_roles);
        let (team, directors) = tokio::try_join!(team, directors)?;
        let intro = self.said("review_intro", &[("server", &self.server.name)]);
        let days = EVERY.num_days().to_string();
        let lines = [
            format!("### :lock: {intro}"),
            self.said("review_readers", &[]),
            String::new(),
            format!(":moderation: {team}"),
            String::new(),
            format!(":crown: {directors}"),
            String::new(),
            self.said("review_outro", &[]),
            format!(
                "-# :clock: {}",
                self.said("review_footer", &[("days", &days)])
            ),
        ];
        Ok(Emojis::of_discord().await.draw(&lines.join("\n")))
    }

    async fn group(
        &self,
        heading: &str,
        user_ids: &Option<Vec<String>>,
        role_ids: &Option<Vec<String>>,
    ) -> Result<String, Failed> {
        let mut users = Vec::new();
        for id in listed(user_ids) {
            let member = server::member(self.server.id(), id).await?;
            let member = member.as_ref().as_ref();
            users.push(member.map_or_else(
                || alerts::mention(id),
                |member| member.user.username.clone(),
            ));
        }
        let roles = listed(role_ids).iter().map(|id| {
            let role = self.server.role(id);
            role.map_or_else(|| alerts::mention(id), |role| format!("@{}", role.name))
        });
        let lines = [
            format!("**{}**", self.said(heading, &[])),
            self.line(":profile:", "users", users),
            self.line(":shield:", "roles", roles.collect()),
        ];
        Ok(lines.join("\n"))
    }

    fn line(&self, icon: &str, label: &str, names: Vec<String>) -> String {
        let label = format!("{icon} **{}**", self.said(label, &[]));
        let names = if names.is_empty() {
            said(self.lang, "y5_wellbeingAccessPolicy_review_none")
        } else {
            names.join(", ")
        };
        self.said("review_line", &[("label", &label), ("names", &names)])
    }
}
