//! The word to the staff after a publication of the rules: nobody is told in private.
// Bot: regulationService.ts, `announceRegulationToStaff`.
use runique::{prelude::*, translation::Lang};

use crate::bot_texts::said;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::channels,
};
use base_web::response::Failure;

const COLOR: u32 = 0x58_65f2;

pub(super) struct Notice<'a> {
    pub guild_id: &'a str,
    /// Where the rules are, and their first message.
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub is_update: bool,
    /// The articles shown, among them all.
    pub active: usize,
    pub total: usize,
    pub lang: Lang,
}

/// The rules are published without it: what fails is logged.
pub(super) async fn tell(staff_channel: &str, notice: Notice<'_>) {
    let guild_id = notice.guild_id;
    let told = async {
        let Some(channel) = channels::to_write_in(guild_id, staff_channel).await? else {
            tracing::warn!(
                guild_id,
                staff_channel,
                "salon d'annonces du staff introuvable"
            );
            return Ok(());
        };
        post(&channel.id, &Message::embed(written(&notice))).await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = told.await {
        tracing::error!(?error, guild_id, "règlement non annoncé au staff");
    }
}

fn written(notice: &Notice<'_>) -> Embed {
    let lang = notice.lang;
    let (guild_id, channel_id) = (notice.guild_id, notice.channel_id);
    let title = if notice.is_update {
        "regulation_staff_notice_updated_title"
    } else {
        "regulation_staff_notice_published_title"
    };
    let channel = format!("<#{channel_id}>");
    let count = format!("{}/{}", notice.active, notice.total);
    Embed {
        title: said(lang, title, &[]),
        url: notice
            .message_id
            .map(|id| format!("https://discord.com/channels/{guild_id}/{channel_id}/{id}")),
        description: Some(said(
            lang,
            "regulation_staff_notice_desc",
            &[("channel", &channel)],
        )),
        color: COLOR,
        fields: vec![(
            said(lang, "regulation_staff_notice_articles", &[]),
            count,
            true,
        )],
        footer: Some(said(lang, "regulation_staff_notice_footer", &[])),
        ..Embed::default()
    }
}
