//! The text written in a picture, read here: no picture leaves the server. A capture that is
//! photographed or cut keeps its words, whatever becomes of its fingerprint.
// Bot: ocrService.ts. Tesseract wanted its contrast stretched and its dark pictures turned
// over; these models only take the shades of grey.
use std::{
    error::Error,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;
use runique::{
    axum::body::Bytes,
    prelude::{Arc, Duration, LazyLock, tokio, tracing},
    tokio::{sync::Semaphore, task::spawn_blocking, time::timeout},
};

use base_writing::sent_values::cut_text;

static DETECTION: &[u8] = include_bytes!("models/text-detection.onnx");
static RECOGNITION: &[u8] = include_bytes!("models/text-recognition.onnx");

/// Beyond, a picture isn't read: a raid would only make everyone wait.
const MOST_WAITING: usize = 6;
const LONGEST_READING: Duration = Duration::from_secs(10);
/// Those before may each take as long as they can.
const LONGEST_WAIT: Duration = Duration::from_secs(10 * MOST_WAITING as u64);
/// The models are then let go.
const IDLE: Duration = Duration::from_secs(5 * 60);
const WIDEST: u32 = 1600;
/// Below, there is nothing to read: an emoji, a thumbnail.
const SMALLEST_SIDE: u32 = 80;
const LONGEST_TEXT: usize = 4000;

type Failure = Box<dyn Error + Send + Sync>;

struct Reader {
    engine: Arc<OcrEngine>,
    used_at: Instant,
}

static READER: Mutex<Option<Reader>> = Mutex::new(None);
static WAITING: AtomicUsize = AtomicUsize::new(0);
static TURN: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

/// A picture waiting or being read, until dropped.
struct Place;

impl Place {
    fn take() -> Option<Self> {
        let place = Self;
        let before = WAITING.fetch_add(1, Ordering::Relaxed);
        (before < MOST_WAITING).then_some(place)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        WAITING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The text of a picture. `None` when nothing could be read, which proves nothing of it.
///
/// A reading that takes too long can't be stopped: it is no longer waited for, and the next
/// one only starts once it is over.
pub async fn text_in(picture: Bytes) -> Option<String> {
    let Some(_place) = Place::take() else {
        tracing::debug!("trop d'images à lire, texte ignoré");
        return None;
    };
    let turn = Arc::clone(&TURN).acquire_owned();
    let turn = timeout(LONGEST_WAIT, turn).await.ok()?.ok()?;
    let reading = spawn_blocking(move || {
        let _turn = turn;
        read(&picture)
    });
    match timeout(LONGEST_READING, reading).await {
        Ok(Ok(Ok(text))) => text,
        Ok(Ok(Err(error))) => {
            tracing::error!(%error, "texte d'une image illisible");
            None
        }
        Ok(Err(error)) => {
            tracing::error!(%error, "lecture d'une image interrompue");
            None
        }
        Err(_) => {
            tracing::warn!("lecture d'une image trop longue, abandonnée");
            None
        }
    }
}

fn read(picture: &[u8]) -> Result<Option<String>, Failure> {
    let Some(grey) = base_images::in_grey(picture, WIDEST, SMALLEST_SIDE) else {
        return Ok(None);
    };
    let size = (u32::try_from(grey.width)?, u32::try_from(grey.height)?);
    let engine = engine()?;
    let input = engine.prepare_input(ImageSource::from_bytes(&grey.shades, size)?)?;
    let text = engine.get_text(&input)?;
    if let Some(reader) = reader().as_mut() {
        reader.used_at = Instant::now();
    }
    Ok(Some(cut_text(&text, LONGEST_TEXT).to_string()))
}

fn reader() -> MutexGuard<'static, Option<Reader>> {
    READER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The models, loaded for the first picture.
fn engine() -> Result<Arc<OcrEngine>, Failure> {
    let mut reader = reader();
    if let Some(reader) = reader.as_mut() {
        reader.used_at = Instant::now();
        return Ok(Arc::clone(&reader.engine));
    }
    let engine = Arc::new(OcrEngine::new(OcrEngineParams {
        detection_model: Some(Model::load_static_slice(DETECTION)?),
        recognition_model: Some(Model::load_static_slice(RECOGNITION)?),
        ..Default::default()
    })?);
    *reader = Some(Reader {
        engine: Arc::clone(&engine),
        used_at: Instant::now(),
    });
    tokio::spawn(let_go_once_idle());
    Ok(engine)
}

async fn let_go_once_idle() {
    let mut wait = IDLE;
    loop {
        tokio::time::sleep(wait).await;
        let mut reader = reader();
        let idle_for = reader.as_ref().map(|reader| reader.used_at.elapsed());
        match idle_for {
            Some(idle_for) if idle_for < IDLE => wait = IDLE - idle_for,
            _ => {
                *reader = None;
                return;
            }
        }
    }
}
