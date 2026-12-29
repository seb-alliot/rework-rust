//! The last transcripts kept, or those a search finds, to attach to a report.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_tickets::records::transcript_reading;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::{
        kept_texts::kept_texts,
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::Texts,
    },
};

const FOUND: &str = "pages/dashboard/security/sanctions/evidence/_transcripts.html";
const TEXTS: &[&str] = &["sta_attach", "sta_empty"];
const MOST_SHOWN: usize = 15;

#[derive(Deserialize)]
pub struct Searched {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
struct Answer {
    transcripts: Vec<Transcript>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transcript {
    id: String,
    channel_name: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct FoundTranscripts {
    rows: Vec<Row>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Row {
    id: String,
    channel: String,
    made_on: DatedText,
}

/// `GET /security/sanctions/evidence/transcripts?q=`
pub async fn find_transcripts(
    Extension(engine): Extension<AEngine>,
    Query(Searched { q }): Query<Searched>,
    visit: Visit,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let asked = format!(
        "/?includeTotal=false&limit={MOST_SHOWN}&q={}",
        runique::urlencoding::encode(q.trim())
    );
    let member = visit.member.clone();
    let answer = read_answer::<Answer>(async {
        transcript_reading::read(visit.engine(), member, query_in(&asked)?).await
    });
    let found = answer.await.map_or_else(Vec::new, |it| it.transcripts);
    let found = FoundTranscripts {
        rows: found.into_iter().map(|one| Row::of(one, &zone)).collect(),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(FOUND, "found", &found).await)
}

impl Row {
    fn of(transcript: Transcript, zone: &Tz) -> Self {
        let made = LocalDate::of(&transcript.created_at, Written::DayAndTime, zone);
        Self {
            id: transcript.id,
            channel: transcript.channel_name,
            made_on: DatedText::of("sta_generated_on", made),
        }
    }
}
