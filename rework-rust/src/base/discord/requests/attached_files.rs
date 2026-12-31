//! Files sent to Discord with a message or a sticker.
use std::hash::{BuildHasher, Hasher, RandomState};

use runique::{axum::body::Bytes, prelude::Serialize};

pub struct AttachedFile {
    /// Its name on Discord; an embed shows it as `attachment://name`.
    pub name: String,
    /// Shared: what was received or drawn is sent without a copy.
    pub content: Bytes,
}

/// A file as the message announces it.
#[derive(Serialize)]
pub(super) struct Announced {
    /// Its place among the files, or its identifier when it is already there.
    pub(super) id: String,
}

/// A form with files (`multipart/form-data`).
pub(crate) struct Form {
    boundary: String,
    body: Vec<u8>,
}

impl Form {
    /// Between the parts comes a text nobody can guess: no file can end its own.
    pub(crate) fn new() -> Self {
        let random = || RandomState::new().build_hasher().finish();
        Self {
            boundary: format!("kotbo-{:016x}{:016x}", random(), random()),
            body: Vec::new(),
        }
    }

    pub(crate) fn text(mut self, name: &str, text: &str) -> Self {
        self.part(&format!("name=\"{name}\""), None, text.as_bytes());
        self
    }

    pub(crate) fn json(mut self, name: &str, json: &[u8]) -> Self {
        self.part(&format!("name=\"{name}\""), Some("application/json"), json);
        self
    }

    pub(crate) fn file(mut self, name: &str, file: &AttachedFile) -> Self {
        let place = format!("name=\"{name}\"; filename=\"{}\"", quoted(&file.name));
        let kind = Some("application/octet-stream");
        self.part(&place, kind, &file.content);
        self
    }

    /// A message with its files.
    pub(super) fn of_message(message: &[u8], files: &[AttachedFile]) -> Self {
        let mut form = Self::new();
        let size: usize = files.iter().map(|file| file.content.len()).sum();
        form.body.reserve(size + message.len());
        let form = form.json("payload_json", message);
        files.iter().enumerate().fold(form, |form, (place, file)| {
            form.file(&format!("files[{place}]"), file)
        })
    }

    fn part(&mut self, place: &str, kind: Option<&str>, content: &[u8]) {
        let mut head = format!(
            "--{}\r\nContent-Disposition: form-data; {place}\r\n",
            self.boundary
        );
        if let Some(kind) = kind {
            head.push_str(&format!("Content-Type: {kind}\r\n"));
        }
        head.push_str("\r\n");
        self.body.extend_from_slice(head.as_bytes());
        self.body.extend_from_slice(content);
        self.body.extend_from_slice(b"\r\n");
    }

    pub(super) fn kind(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    pub(super) fn into_body(mut self) -> Vec<u8> {
        let end = format!("--{}--\r\n", self.boundary);
        self.body.extend_from_slice(end.as_bytes());
        self.body
    }
}

/// A name that can't leave its quotes, written as browsers do.
fn quoted(name: &str) -> String {
    name.replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}
