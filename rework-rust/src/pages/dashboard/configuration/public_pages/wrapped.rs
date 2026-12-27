//! Where the Wrapped is announced.
use runique::{error, http::request::Request as Page, prelude::*};

use super::{PATH, WRAPPED, server_name};
use base_auth::signed_in::SignedIn;
use base_discord::{
    rights::{bot_rights, permissions},
    server_content::server::{self, kind},
};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    server_choices,
};
use guild_core::{journal, network::data_server, wrapped::announcement};
use guild_public_pages::formulaires::WrappedAnnouncement;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::{
        form_choices::{Choice, with_missing_choices},
        htmx_forms::{is_from_htmx, refused},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const ANNOUNCE_FORM: &str = "pages/dashboard/configuration/_wrapped_announce_form.html";

const WRAPPED_TEXTS: &[&str] = &[
    "common_save",
    "wr_announce_channel",
    "wr_announce_channel_desc",
    "wr_announce_msg_body",
    "wr_announce_msg_button",
    "wr_announce_preview",
    "wr_announce_save_error",
    "wr_announce_toggle",
];

/// Whether and where the bot announces the Wrapped, as its route answers it.
#[derive(Deserialize)]
pub(super) struct Announce {
    settings: AnnounceSettings,
    announced: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnnounceSettings {
    enabled: bool,
    channel_id: Option<String>,
}

/// What `_wrapped_announce_form.html` shows.
#[derive(Serialize)]
pub(super) struct Wrapped {
    pub(super) form: WrappedAnnouncement,
    action: String,
    note: String,
    title: String,
    is_refused: bool,
    text: &'static Texts,
}

/// `POST /public-pages/wrapped`: each choice is saved as it is made. Refused, the
/// form comes back as it was.
pub async fn save_announcement(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let page = link_to(id, PATH);
    let Some(before) = announce_of(&visit).await else {
        let why = text("wr_announce_save_error");
        let failure = Failure::refused(StatusCode::BAD_GATEWAY, &why);
        return Ok(refused(&request, failure, &page).await);
    };
    let mut sent = request.form::<WrappedAnnouncement>(WrappedAnnouncement::NAME);
    sent.offer(channels_for(&visit, &before).await);
    let is_saved = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => {
            let channel = form.channel();
            let is_open = match &channel {
                Some(channel) if channel_differs(&before, channel) => {
                    may_announce_in(id, channel).await
                }
                _ => true,
            };
            if is_open {
                let data_id = data_server(&engine.db, id).await;
                form.write(&engine.db, &data_id).await?;
                note(&engine, &visit, &form).await;
            }
            is_open
        }
        Err(_) => false,
    };
    if !is_from_htmx(&request.headers) {
        if !is_saved {
            error!(request.notices => text("wr_announce_save_error"));
        }
        return Ok(Redirect::to(&page).into_response());
    }
    let now = if is_saved {
        announce_of(&visit).await.unwrap_or(before)
    } else {
        before
    };
    let mut wrapped = Wrapped::of(now, &visit, &request).await;
    wrapped.is_refused = !is_saved;
    Ok(render_page(request, ANNOUNCE_FORM, None, WRAPPED, &wrapped))
}

async fn note(engine: &AEngine, visit: &Visit, form: &WrappedAnnouncement) {
    let channel = form.channel();
    let action = if form.is_on() {
        "Annonce du Wrapped réglée"
    } else {
        "Annonce du Wrapped désactivée"
    };
    let entry = journal::Entry {
        module: "Wrapped",
        action,
        details: "",
        kind: "Settings",
        channel_id: channel.as_deref(),
    };
    journal::note(&engine.db, &visit.member, entry).await;
}

fn channel_differs(before: &Announce, channel: &str) -> bool {
    before.settings.channel_id.as_deref() != Some(channel)
}

/// Whether the bot may post the announcement, a picture, in `channel_id`.
/// Bot: `describeChannels` of `wrappedAnnounce.ts`.
async fn may_announce_in(guild_id: &str, channel_id: &str) -> bool {
    const NEEDED: [(&str, u128); 3] = [
        ("ViewChannel", permissions::VIEW_CHANNEL),
        ("SendMessages", permissions::SEND_MESSAGES),
        ("AttachFiles", permissions::ATTACH_FILES),
    ];
    let (server, rights) = tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id));
    let Ok(server) = server else {
        return false;
    };
    let (Some(server), Some(rights)) = ((*server).as_ref(), rights) else {
        return false;
    };
    server
        .channel(channel_id)
        .is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT))
        && rights.lacks_in(server, channel_id, &NEEDED).is_empty()
}

/// `None` for those who aren't administrators.
pub(super) async fn wrapped_for(visit: &Visit, request: &Page) -> Option<Wrapped> {
    if !visit.member.access.can_manage_settings() {
        return None;
    }
    let announce = announce_of(visit).await?;
    Some(Wrapped::of(announce, visit, request).await)
}

async fn announce_of(visit: &Visit) -> Option<Announce> {
    read_answer(async {
        announcement::read(
            visit.engine(),
            SignedIn(visit.member.session.clone()),
            path_with("guild_id", visit.guild_id())?,
        )
        .await
    })
    .await
}

/// The channels to pick from, as `(id, name)`, the one picked included.
async fn channels_for(visit: &Visit, announce: &Announce) -> Vec<(String, String)> {
    let channels = server_choices::writable_channels(visit).await;
    with_missing_choices(
        channels.unwrap_or_default(),
        &[&announce.settings.channel_id],
        "",
    )
    .into_iter()
    .map(|Choice { id, name }| (id, name))
    .collect()
}

impl Wrapped {
    pub(super) async fn of(announce: Announce, visit: &Visit, request: &Page) -> Self {
        let mut form = request.form::<WrappedAnnouncement>(WrappedAnnouncement::NAME);
        let (channels, guild) = tokio::join!(channels_for(visit, &announce), server_name(visit));
        form.offer(channels);
        let Announce {
            settings,
            announced,
        } = announce;
        form.add_value("enabled", &settings.enabled.to_string());
        form.add_value(
            "channel_id",
            settings.channel_id.as_deref().unwrap_or_default(),
        );
        Self {
            form,
            action: format!("{}/wrapped", link_to(visit.guild_id(), PATH)),
            note: text(if announced {
                "wr_announce_done"
            } else {
                "wr_announce_when"
            }),
            title: text_with("wr_announce_msg_title", &[("guild", &guild)]),
            is_refused: false,
            text: kept_texts(WRAPPED_TEXTS),
        }
    }
}
