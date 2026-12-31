//! What a picture is known by: three hashes of each of its views, and the picture itself in
//! 32 by 32. Written in the catalogue as text, which the TypeScript bot reads too.
// Bot: imageForensics.ts, `computeFingerprint`, `serializeFingerprint`, `parseFingerprint`.
use base64::{Engine, engine::general_purpose::STANDARD};

use crate::content::vision::recognition::{
    hashes::{Frequencies, SIDE, across, downwards},
    shades::{middle, mirrored, reduced, trimmed},
};
use base_images::Grey;

/// The views, in the order they are written: the whole picture, without its borders, that
/// one mirrored, then its middle, cut closer and closer.
pub(in crate::content::vision) const RAW: usize = 0;
pub(in crate::content::vision) const TRIMMED: usize = 1;
pub(in crate::content::vision) const MIRRORED: usize = 2;
pub(in crate::content::vision) const MIDDLE: usize = 3;
pub(in crate::content::vision) const CLOSER: usize = 4;
pub(in crate::content::vision) const CLOSEST: usize = 5;
const VIEWS: usize = 6;
/// What each of the last three leaves out of each side.
const INSETS: [f64; 3] = [0.06, 0.12, 0.2];

const VERSION: &str = "v2";

#[derive(Clone, Copy, Default)]
pub(in crate::content::vision) struct View {
    pub across: u64,
    pub downwards: u64,
    pub frequencies: u64,
}

pub struct Fingerprint {
    /// Width over height, without its borders then with them.
    pub(in crate::content::vision) aspect: f64,
    pub(in crate::content::vision) raw_aspect: f64,
    /// Almost plain: only the very same file can be told.
    pub is_flat: bool,
    pub(in crate::content::vision) views: [View; VIEWS],
    /// The oldest have none.
    pub(in crate::content::vision) signature: Option<Vec<u8>>,
}

impl View {
    /// And whether what it shows is almost plain.
    fn of(grey: &Grey) -> (Self, bool) {
        let frequencies = Frequencies::of(&reduced(grey, SIDE, SIDE));
        let view = Self {
            across: across(&reduced(grey, 9, 8)),
            downwards: downwards(&reduced(grey, 8, 9)),
            frequencies: frequencies.hash,
        };
        (view, frequencies.is_flat)
    }

    fn written(&self) -> String {
        let Self {
            across,
            downwards,
            frequencies,
        } = self;
        format!("{across:016x}.{downwards:016x}.{frequencies:016x}")
    }

    fn read(text: &str) -> Option<Self> {
        let mut hashes = text.split('.').map(hash_in);
        let view = Self {
            across: hashes.next()??,
            downwards: hashes.next()??,
            frequencies: hashes.next()??,
        };
        hashes.next().is_none().then_some(view)
    }
}

/// The hash written in sixteen digits.
fn hash_in(text: &str) -> Option<u64> {
    let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if text.len() != 16 || !text.bytes().all(is_digit) {
        return None;
    }
    u64::from_str_radix(text, 16).ok()
}

impl Fingerprint {
    pub fn of(grey: &Grey) -> Self {
        let trimmed = trimmed(grey);
        let content = trimmed.as_ref().unwrap_or(grey);
        let (of_content, is_flat) = View::of(content);
        let mut views = [View::default(); VIEWS];
        views[RAW] = View::of(grey).0;
        views[TRIMMED] = of_content;
        views[MIRRORED] = View::of(&mirrored(content)).0;
        for (view, inset) in views[MIDDLE..].iter_mut().zip(INSETS) {
            *view = View::of(&middle(grey, inset)).0;
        }
        Self {
            aspect: aspect_of(content),
            raw_aspect: aspect_of(grey),
            is_flat,
            views,
            signature: Some(reduced(content, SIDE, SIDE)),
        }
    }

    /// The hash the entries are first sorted by.
    pub fn first_hash(&self) -> String {
        format!("{:016x}", self.views[RAW].across)
    }

    pub fn written(&self) -> String {
        let thousandths = |aspect: f64| (aspect * 1000.0).round();
        let mut parts = vec![
            VERSION.to_string(),
            format!(
                "{}/{}",
                thousandths(self.aspect),
                thousandths(self.raw_aspect)
            ),
            u8::from(self.is_flat).to_string(),
        ];
        parts.extend(self.views.iter().map(View::written));
        parts.extend(self.signature.as_ref().map(|one| STANDARD.encode(one)));
        parts.join(";")
    }

    /// `None` for what isn't one, or was written before the views.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.split(';');
        if parts.next()? != VERSION {
            return None;
        }
        let (aspect, raw_aspect) = parts.next()?.split_once('/')?;
        let is_flat = parts.next()? == "1";
        let mut views = [View::default(); VIEWS];
        for view in &mut views {
            *view = View::read(parts.next()?)?;
        }
        let signature = parts.next().and_then(|text| STANDARD.decode(text).ok());
        Some(Self {
            aspect: aspect_in(aspect)?,
            raw_aspect: aspect_in(raw_aspect)?,
            is_flat,
            views,
            signature: signature.filter(|one| one.len() == SIDE * SIDE),
        })
    }
}

fn aspect_of(grey: &Grey) -> f64 {
    grey.width as f64 / grey.height as f64
}

fn aspect_in(text: &str) -> Option<f64> {
    let thousandths: f64 = text.parse().ok()?;
    (thousandths > 0.0).then_some(thousandths / 1000.0)
}
