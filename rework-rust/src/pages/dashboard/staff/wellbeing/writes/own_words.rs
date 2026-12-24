//! What the cell words for itself.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, from_value, json},
        *,
    },
};

use super::here;
use crate::{
    PART,
    saved::Customization,
    setup::customization::{Block, Blocks},
    texts,
};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{
        OwnCategories, OwnCrisisTasks, OwnNoteTemplates, OwnPlans, OwnTags, WordsImport,
    },
};
use pages_core::dashboard::{
    shared::{
        forms::htmx_forms::{check_token, refused, telling_script},
        page::member_visit::{OwnVisit, Visit, render_page},
        writing::translated_texts::{Texts, text, texts as translated},
    },
    staff::answers::{answer_of_write, named, sent_form_and_values},
};

const BLOCKS: &str = "pages/dashboard/staff/_wellbeing_blocks.html";

/// What `BLOCKS` shows.
#[derive(Serialize)]
struct BlocksPart {
    blocks: Blocks,
    here: String,
    /// The block that sent the form takes its place, the others go where they are.
    out_of_band: bool,
    text: Texts,
}

/// The `blocks` as they were kept, or why they weren't.
async fn redrawn(
    visit: &Visit,
    request: Page,
    sent: impl Future<Output = Result<Value, Failure>>,
    blocks: Vec<Block>,
    out_of_band: bool,
    said: &str,
) -> Response {
    let customization = match sent.await {
        Ok(mut answer) => answer["customization"].take(),
        Err(failure) => return refused(&request, failure, &here(visit)).await,
    };
    let Ok(saved) = from_value::<Customization>(customization) else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let part = BlocksPart {
        blocks: Blocks::of(saved, blocks),
        here: here(visit),
        out_of_band,
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, BLOCKS, None, PART, &part);
    telling_script(part, Some(&text(said)), "wb:words-changed", &json!({}))
}

async fn keep_words(visit: &Visit, body: Map<String, Value>) -> Result<Value, Failure> {
    let sent = answer_of_write(async {
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        let body = JsonBody(Value::Object(body));
        wellbeing::setup::customization_changes::save_customization(engine, member, body).await
    });
    sent.await
}

/// `POST /wellbeing/custom/{block}`.
pub async fn save_words(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let Some(block) = Block::named(&named(&request, "block")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = match block {
        Block::Categories => sent_form_and_values::<OwnCategories>(&request)
            .await
            .map(|sent| sent.1),
        Block::Tags => sent_form_and_values::<OwnTags>(&request)
            .await
            .map(|sent| sent.1),
        Block::CrisisTasks => sent_form_and_values::<OwnCrisisTasks>(&request)
            .await
            .map(|sent| sent.1),
        Block::TaskPlans => sent_form_and_values::<OwnPlans>(&request)
            .await
            .map(|sent| sent.1),
        Block::NoteTemplates => sent_form_and_values::<OwnNoteTemplates>(&request)
            .await
            .map(|sent| sent.1),
    };
    let sent = async { keep_words(&visit, body?).await };
    let blocks = vec![block];
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        false,
        "toast_wb_custom_saved",
    )
    .await
}

/// `POST /wellbeing/custom/crisisTasks/usual`: the steps of the bot again.
pub async fn use_usual_steps(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let checked = check_token(&request);
    let sent = async {
        checked?;
        let none = Map::from_iter([("crisisTasks".to_owned(), json!([]))]);
        keep_words(&visit, none).await
    };
    let blocks = vec![Block::CrisisTasks];
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        false,
        "toast_wb_custom_saved",
    )
    .await
}

/// `POST /wellbeing/custom/import`: the words of another cell of the network.
pub async fn import_words(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let (body, blocks) = match sent_form_and_values::<WordsImport>(&request).await {
        Ok((_, body)) => {
            let kinds = body["kinds"].as_array().into_iter().flatten();
            let blocks = kinds.filter_map(|kind| Block::named(kind.as_str()?));
            let blocks = blocks.collect();
            (Ok(body), blocks)
        }
        Err(failure) => (Err(failure), Vec::new()),
    };
    let sent = async {
        let body = JsonBody(Value::Object(body?));
        let sent = answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::customization_changes::import(engine, member, body).await
        });
        sent.await
    };
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        true,
        "toast_wb_custom_imported",
    )
    .await
}
