//! `/leveling`: the staff sees, gives, takes or sets the XP or the level of a member.
use runique::prelude::*;

use super::{reason_of, standing::Standing};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_writing::format::grouped_number;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{PRIMARY, SUCCESS, refusal},
    sending::calls::CommandCall,
};
use guild_progression::levels::{
    LevelSettings,
    xp::{self, Given, Reached},
};

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call, "c2_leveling_guild_only").await;
    };
    let Some(target) = call.member("membre") else {
        return refuse(call, "c2_leveling_generic_error").await;
    };
    if target.user.bot {
        return refuse(call, "c2_leveling_bot_target_error").await;
    }
    let order = Order {
        call,
        guild_id,
        user_id: &target.user.id.to_string(),
        emojis: &Emojis::of_discord().await,
    };
    if let [_, "voir"] = call.path()[..] {
        let shown = order.shown().await;
        let shown = shown.unwrap_or_else(|failure| order.failed(&failure));
        return call.answer_privately(&shown).await;
    }
    // Roles and an announcement may follow: longer than Discord waits.
    call.answer_later().await?;
    let done = order.carried_out().await;
    let done = done.unwrap_or_else(|failure| order.failed(&failure));
    call.edit_answer(&done).await
}

async fn refuse(call: &CommandCall, reason: &str) -> Result<(), Failed> {
    let title = said(call.lang, "c2_leveling_error_title");
    let emojis = Emojis::of_discord().await;
    let refusal = refusal(&emojis, &title, &said(call.lang, reason));
    call.answer_privately(&refusal).await
}

/// What the staff asked, about whom.
struct Order<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    user_id: &'a str,
    emojis: &'a Emojis,
}

impl Order<'_> {
    fn number(&self, number: i64) -> String {
        grouped_number(number, self.call.lang.code())
    }

    fn failed(&self, failure: &Failed) -> Message {
        let Self {
            guild_id, user_id, ..
        } = *self;
        tracing::error!(%failure, guild_id, user_id, "commande /leveling en échec");
        let lang = self.call.lang;
        let title = said(lang, "c2_leveling_error_title");
        let reason = reason_of(lang, failure, "c2_leveling_generic_error");
        refusal(self.emojis, &title, &reason)
    }

    async fn standing(&self, settings: &LevelSettings) -> Result<Standing, DbErr> {
        let db = &self.call.engine.db;
        Standing::read(db, self.guild_id, self.user_id, &settings.curve).await
    }

    async fn settings(&self) -> Result<LevelSettings, DbErr> {
        LevelSettings::read(&self.call.engine.db, self.guild_id).await
    }

    async fn shown(&self) -> Result<Message, Failed> {
        let lang = self.call.lang;
        let standing = self.standing(&self.settings().await?).await?;
        let title = said_with(
            lang,
            "c2_leveling_progress_title",
            &[("userId", self.user_id)],
        );
        let body = said_with(
            lang,
            "c2_leveling_progress_body",
            &[
                ("level", &standing.level.to_string()),
                ("rank", &standing.rank.to_string()),
                ("totalXp", &self.number(standing.xp)),
                ("xpCurrent", &self.number(standing.xp_in_level)),
                ("xpRequired", &self.number(standing.xp_asked)),
            ],
        );
        let level = self.emojis.draw(":level:");
        let parts = vec![
            Component::text(format!("### {level} {title}")),
            Component::text(body),
        ];
        Ok(Message::components(vec![Component::container(
            Some(PRIMARY),
            parts,
        )]))
    }

    /// Does what was asked, and tells it.
    async fn carried_out(&self) -> Result<Message, Failed> {
        let amount = self.call.integer("montant").unwrap_or(0);
        match self.call.path()[..] {
            [_, "reset"] => {
                self.set(0).await?;
                let body = said_with(
                    self.call.lang,
                    "c2_leveling_reset_body",
                    &[("userId", self.user_id)],
                );
                Ok(self.done("c2_leveling_reset_title", &body))
            }
            ["xp", "add"] => {
                let engine = &self.call.engine;
                let given = Given {
                    by_staff: true,
                    ..Given::default()
                };
                let reached = xp::give(engine, self.guild_id, self.user_id, amount, given).await?;
                let texts = ("c2_leveling_xp_added_title", "c2_leveling_xp_add_body");
                Ok(self.moved(texts, amount, reached))
            }
            ["xp", "remove"] => {
                let engine = &self.call.engine;
                let reached = xp::take(engine, self.guild_id, self.user_id, amount).await?;
                let texts = ("c2_leveling_xp_removed_title", "c2_leveling_xp_remove_body");
                Ok(self.moved(texts, amount, reached))
            }
            ["xp", "set"] => {
                let reached = self.set(amount).await?;
                let texts = ("c2_leveling_xp_set_title", "c2_leveling_xp_set_body");
                Ok(self.now_at(texts, reached))
            }
            ["level", "add"] => {
                let title = "c2_leveling_level_added_title";
                self.move_level(title, amount).await
            }
            ["level", "remove"] => {
                let title = "c2_leveling_level_removed_title";
                self.move_level(title, -amount).await
            }
            ["level", "set"] => {
                let level = self.call.integer("niveau").unwrap_or(0);
                self.set_level("c2_leveling_level_set_title", level).await
            }
            _ => Err(Failed::Undelivered("sous-commande de /leveling inconnue")),
        }
    }

    async fn set(&self, xp: i64) -> Result<Reached, DbErr> {
        xp::set(&self.call.engine, self.guild_id, self.user_id, xp, None).await
    }

    async fn move_level(&self, title: &str, levels: i64) -> Result<Message, Failed> {
        let standing = self.standing(&self.settings().await?).await?;
        self.set_level(title, standing.level.saturating_add(levels))
            .await
    }

    /// Brings the member to the first XP of `level`.
    async fn set_level(&self, title: &str, level: i64) -> Result<Message, Failed> {
        let curve = self.settings().await?.curve;
        let reached = self.set(curve.xp_for(Ord::max(0, level) - 1)).await?;
        Ok(self.now_at((title, "c2_leveling_level_change_body"), reached))
    }

    /// Tells the XP given or taken, and where the member is now; nowhere for who never
    /// gained any.
    fn moved(&self, (title, body): (&str, &str), amount: i64, reached: Option<Reached>) -> Message {
        let (level, xp) = reached.map_or((0, 0), |reached| (reached.level, reached.xp));
        let body = said_with(
            self.call.lang,
            body,
            &[
                ("amount", &amount.to_string()),
                ("emoji", &self.emojis.draw(":xp:")),
                ("userId", self.user_id),
                ("levelEmoji", &self.emojis.draw(":level:")),
                ("level", &level.to_string()),
                ("xp", &self.number(xp)),
            ],
        );
        self.done(title, &body)
    }

    fn now_at(&self, (title, body): (&str, &str), reached: Reached) -> Message {
        let body = said_with(
            self.call.lang,
            body,
            &[
                ("userId", self.user_id),
                ("emoji", &self.emojis.draw(":level:")),
                ("level", &reached.level.to_string()),
                ("xp", &self.number(reached.xp)),
            ],
        );
        self.done(title, &body)
    }

    fn done(&self, title: &str, body: &str) -> Message {
        let check = self.emojis.draw(":success:");
        let title = said(self.call.lang, title);
        let text = Component::text(format!("{check} **{title}**\n{body}"));
        Message::components(vec![Component::container(Some(SUCCESS), vec![text])])
    }
}
