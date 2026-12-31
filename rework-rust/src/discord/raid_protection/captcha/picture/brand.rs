//! What a captcha shows of its server: its icon, and the color that comes out of it.
use image::{RgbaImage, imageops::FilterType};
use runique::prelude::*;

use base_discord::{
    requests::api::HTTP,
    server_content::server::{self, Server},
};
use base_discord_people::identities::still_icon_of;
use discord_automod::message_filters::short_memory::ShortMemory;

/// How wide the icon is drawn.
pub const ICON: u32 = 76;
const ASKED_SIZE: u16 = 128;
const LONGEST_WAIT: Duration = Duration::from_secs(4);
/// An icon without any color.
const USUAL_COLOR: [u8; 3] = [88, 101, 242];

pub struct Brand {
    pub icon: RgbaImage,
    pub color: [u8; 3],
}

/// `None` in it for a server without an icon, or whose icon can't be read for now.
pub async fn of_server(guild_id: &str) -> Arc<Option<Brand>> {
    static KNOWN: LazyLock<ShortMemory<Option<Brand>>> =
        LazyLock::new(|| ShortMemory::new(Duration::from_secs(3600)));

    let server = match server::server(guild_id).await {
        Ok(server) => server,
        Err(error) => {
            tracing::debug!(%error, guild_id, "icône du captcha non lue");
            return Arc::new(None);
        }
    };
    let Some((server, icon)) = (*server).as_ref().and_then(with_icon) else {
        return Arc::new(None);
    };
    let name = format!("{guild_id}:{icon}");
    if let Some(known) = KNOWN.recall(&name) {
        return known;
    }
    KNOWN.keep(&name, read(server).await)
}

fn with_icon(server: &Server) -> Option<(&Server, &str)> {
    Some((server, server.icon.as_deref()?))
}

async fn read(server: &Server) -> Option<Brand> {
    let address = still_icon_of(server, ASKED_SIZE, "png")?;
    let answer = HTTP.get(address).timeout(LONGEST_WAIT).send().await.ok()?;
    let content = answer.error_for_status().ok()?.bytes().await.ok()?;
    tokio::task::spawn_blocking(move || drawn_from(&content))
        .await
        .ok()?
}

fn drawn_from(content: &[u8]) -> Option<Brand> {
    let icon = image::load_from_memory(content).ok()?;
    Some(Brand {
        icon: icon
            .resize_exact(ICON, ICON, FilterType::Triangle)
            .to_rgba8(),
        color: main_color(&icon.resize_exact(32, 32, FilterType::Triangle).to_rgba8()),
    })
}

/// The mean of the pixels that have a color: greys say nothing of the server.
fn main_color(icon: &RgbaImage) -> [u8; 3] {
    let colored = icon.pixels().map(|pixel| pixel.0).filter(|[r, g, b, a]| {
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        *a >= 200 && most - least >= 30
    });
    let mut sums = [0_u32; 3];
    let mut count = 0;
    for pixel in colored {
        for (sum, part) in sums.iter_mut().zip(pixel) {
            *sum += u32::from(part);
        }
        count += 1;
    }
    if count == 0 {
        return USUAL_COLOR;
    }
    sums.map(|sum| ((sum + count / 2) / count) as u8)
}
