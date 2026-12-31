//! The pictures of a message, downloaded from Discord and looked at.
// Bot: visionService.ts, `downloadImage`, `analyzeBuffer`; trustedImageUrl.ts.
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, Url, redirect::Policy};
use runique::{
    axum::body::Bytes,
    prelude::*,
    sha2::Digest,
    tokio::{sync::Semaphore, task::spawn_blocking},
};

use crate::content::vision::recognition::{fingerprint::Fingerprint, qr_codes};
use base_images::Grey;
use base_security::crypto::hex;

const HEAVIEST: usize = 10 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);
/// The address of the picture of an embed may lead anywhere, the network of the bot
/// included: only these are followed.
const HOSTS: [&str; 4] = [
    "discordapp.com",
    "discordapp.net",
    "discord.com",
    "discord.media",
];
/// Wider, a picture takes longer to look at and says no more.
const WIDEST: u32 = 512;
const THUMBNAIL_SIDE: u32 = 160;
const THUMBNAIL_QUALITY: u8 = 70;

/// Once open, a picture takes much more memory than its file.
static OPEN_AT_ONCE: Semaphore = Semaphore::const_new(2);

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .user_agent("Kotbo")
        .timeout(PATIENCE)
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client can be built")
});

/// Where a picture is, and its name in the message.
#[derive(Clone)]
pub struct Source {
    pub url: String,
    pub name: String,
}

pub struct Picture {
    pub name: String,
    pub content: Bytes,
    pub sha256: String,
    pub has_qr_code: bool,
    pub fingerprint: Fingerprint,
    pub(in crate::content::vision) grey: Grey,
}

impl Picture {
    /// In a small JPEG, written as an address: those of Discord expire.
    pub async fn thumbnail(&self) -> Option<String> {
        let content = self.content.clone();
        let small = base_images::as_thumbnail(content, THUMBNAIL_SIDE, THUMBNAIL_QUALITY).await?;
        Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(small)))
    }
}

/// The JPEG behind the address of a thumbnail.
pub fn content_of_thumbnail(address: &str) -> Option<Vec<u8>> {
    let (_, content) = address.split_once(',')?;
    let content = STANDARD.decode(content).ok()?;
    (!content.is_empty()).then_some(content)
}

/// The pictures that can be read, in the same order.
pub async fn open_all(sources: Vec<Source>) -> Vec<Arc<Picture>> {
    let opening: Vec<_> = sources
        .into_iter()
        .map(|source| tokio::spawn(open(source)))
        .collect();
    let mut pictures = Vec::with_capacity(opening.len());
    for picture in opening {
        if let Ok(Some(picture)) = picture.await {
            pictures.push(Arc::new(picture));
        }
    }
    pictures
}

/// `None` for what isn't on Discord, is too heavy or can't be read.
async fn open(source: Source) -> Option<Picture> {
    if !is_trusted(&source.url) {
        return None;
    }
    let content = match download(&source.url).await {
        Ok(content) => content?,
        Err(error) => {
            tracing::debug!(error = %error.without_url(), "image non téléchargée");
            return None;
        }
    };
    let _turn = OPEN_AT_ONCE.acquire().await.ok()?;
    let name = source.name;
    let looking = spawn_blocking(move || look_at(name, content));
    looking.await.ok().flatten()
}

fn look_at(name: String, content: Bytes) -> Option<Picture> {
    let grey = base_images::in_grey(&content, WIDEST, 1)?;
    Some(Picture {
        name,
        sha256: hex(&Sha256::digest(&content)),
        content,
        has_qr_code: qr_codes::has_one(&grey),
        fingerprint: Fingerprint::of(&grey),
        grey,
    })
}

fn is_trusted(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    let is_discord = |host: &str| {
        HOSTS.iter().any(|known| {
            let before = host.strip_suffix(known);
            before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
        })
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(is_discord)
}

/// Stops as soon as there is too much of it, whatever Discord announced.
async fn download(address: &str) -> Result<Option<Bytes>, reqwest::Error> {
    let mut answer = HTTP.get(address).send().await?;
    let announced = answer.content_length().unwrap_or(0);
    if !answer.status().is_success() || announced > HEAVIEST as u64 {
        return Ok(None);
    }
    let mut content = Vec::new();
    while let Some(part) = answer.chunk().await? {
        if content.len() + part.len() > HEAVIEST {
            return Ok(None);
        }
        content.extend_from_slice(&part);
    }
    Ok((!content.is_empty()).then(|| content.into()))
}
