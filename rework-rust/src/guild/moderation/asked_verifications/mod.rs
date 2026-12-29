//! The proof of identity asked to a member: its link, the message that carries it, how
//! it gets to them, and the warnings that ask for it by themselves.
// Bot: securityVerificationService.ts.
pub mod asked_too_often;
pub mod delivery;
pub mod threshold;

use runique::chrono::TimeDelta;
use runique::sea_orm::{DerivePartialModel, TransactionTrait};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use crate::bot_texts::said;
use base_database::db::now;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component},
};
use base_security::crypto::{hex, random_bytes};
use base_settings::SETTINGS;
use base_writing::format::iso_date;
use entities_protection::security_verification::{
    ActiveModel, Column, Entity, Model, VerificationLevel, VerificationStatus,
};
use entities_servers::guild;

const LASTS: TimeDelta = TimeDelta::hours(24);
/// Asking silences the member and writes to them: once a week at the most.
pub const ASKED_AGAIN_AFTER: TimeDelta = TimeDelta::days(7);

/// Opens a verification for the member; the one they had can't be used any more.
pub async fn ask(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    level: VerificationLevel,
    appeal_id: Option<&str>,
) -> Result<Model, DbErr> {
    const SECRET: usize = 32;

    let secret = random_bytes::<SECRET>();
    let secret = secret.ok_or_else(|| DbErr::Custom("aucun nombre au hasard".to_string()))?;
    let transaction = db.begin().await?;
    let ended = ActiveModel {
        status: Set(VerificationStatus::Expired),
        ..Default::default()
    };
    Entity::update_many()
        .set(ended)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Status.eq(VerificationStatus::Pending))
        .exec(&transaction)
        .await?;
    let asked = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        // Sixty-four hexadecimal digits: who holds them passes for the member.
        token: Set(hex(&secret)),
        level: Set(level),
        appeal_id: Set(appeal_id.map(str::to_string)),
        status: Set(VerificationStatus::Pending),
        expires_at: Set(now() + LASTS),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(asked)
}

/// Where the member proves who they are.
pub fn link_of(asked: &Model) -> String {
    let (guild_id, token) = (&asked.guild_id, &asked.token);
    format!("{}/verify/{guild_id}/{token}", SETTINGS.dashboard_url)
}

/// The words the server chose for the message.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Wording {
    pub verification_embed_title: String,
    pub verification_embed_desc: String,
    pub verification_embed_color: String,
}

impl Wording {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }

    /// The message that carries the link, with `reason` when it says one.
    pub fn message(
        &self,
        server_name: &str,
        link: &str,
        reason: Option<(String, String)>,
        lang: Lang,
    ) -> Message {
        const BLURPLE: u32 = 0x58_65_f2;

        let why = (
            said(lang, "x8_secverif_why_name", &[]),
            said(lang, "x8_secverif_why_value_link", &[]),
            false,
        );
        let color = self.verification_embed_color.replace('#', "");
        let mut fields = vec![why];
        fields.extend(reason.map(|(name, reason)| (name, reason, false)));
        let embed = Embed {
            title: self.verification_embed_title.clone(),
            description: Some(self.verification_embed_desc.clone()),
            color: u32::from_str_radix(&color, 16).unwrap_or(BLURPLE),
            fields,
            footer: Some(said(
                lang,
                "x8_secverif_footer",
                &[("guildName", server_name)],
            )),
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let open = Button::link(link, said(lang, "x8_secverif_verify_button", &[]));
        let open = Component::buttons(vec![open.with_emoji("🔐")]);
        Message::embed(embed).with_components(vec![open])
    }
}

/// Whether the member can be asked again: the sheet of the member and the refusal of the
/// server follow the same rule.
#[derive(Clone, Copy)]
pub struct Recent {
    /// The link they have still works.
    pub has_pending: bool,
    pub cooldown_until: Option<NaiveDateTime>,
}

pub async fn recent(db: &ADb, guild_id: &str, user_id: &str) -> Result<Recent, DbErr> {
    const READ: u64 = 10;

    let asked: Vec<(VerificationStatus, NaiveDateTime, NaiveDateTime)> =
        search!(Entity => GuildId eq guild_id, UserId eq user_id, desc CreatedAt)
            .into_select()
            .select_only()
            .columns([Column::Status, Column::ExpiresAt, Column::CreatedAt])
            .limit(READ)
            .into_tuple()
            .all(db)
            .await?;
    let at = now();
    let has_pending = asked
        .iter()
        .any(|(status, expires_at, _)| *status == VerificationStatus::Pending && *expires_at > at);
    let cooldown_until = asked
        .first()
        .map(|(_, _, asked_at)| *asked_at + ASKED_AGAIN_AFTER)
        .filter(|until| *until > at);
    Ok(Recent {
        has_pending,
        cooldown_until,
    })
}
