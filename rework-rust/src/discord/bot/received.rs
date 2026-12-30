//! What Discord sends, made readable for twilight, which doesn't know its latest
//! components.
use std::{future::poll_fn, pin::Pin};

use runique::prelude::serde_json::{self, Value};
use twilight_gateway::{
    Event, EventTypeFlags, Message, StreamExt,
    error::{ReceiveMessageError, ReceiveMessageErrorType},
    parse,
};

const MENU: u64 = 3;
const RADIO: u64 = 21;
const FOLDED: u64 = 24;

/// The next event among those `heard`. Dropped while it waits, it loses nothing.
pub async fn next_event<S>(
    shard: &mut S,
    heard: EventTypeFlags,
) -> Option<Result<Event, ReceiveMessageError>>
where
    S: StreamExt<Item = Result<Message, ReceiveMessageError>> + Unpin,
{
    loop {
        let received = poll_fn(|context| Pin::new(&mut *shard).poll_next(context)).await?;
        let text = match received {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(frame)) => return Some(Ok(Event::GatewayClose(frame))),
            Err(error) => return Some(Err(error)),
        };
        if let Some(event) = parse(readable(text), heard).transpose() {
            return Some(event.map(Into::into));
        }
    }
}

/// Why it couldn't be read. Never the event itself, which the error holds: it says who
/// wrote what.
pub fn why(error: &ReceiveMessageError) -> &'static str {
    match error.kind() {
        ReceiveMessageErrorType::Deserializing { .. } => "événement de forme inconnue",
        ReceiveMessageErrorType::Reconnect => "reconnexion impossible",
        _ => "décompression impossible",
    }
}

fn readable(text: String) -> String {
    if !text.contains(r#""type":21"#) && !text.contains(r#""type":24"#) {
        return text;
    }
    let Ok(mut event) = serde_json::from_str::<Value>(&text) else {
        return text;
    };
    adapt(&mut event["d"]);
    // In the order of Discord: twilight takes the first `t`, `s` and `op` it finds.
    format!(
        r#"{{"t":{},"s":{},"op":{},"d":{}}}"#,
        event["t"], event["s"], event["op"], event["d"]
    )
}

/// A folded part loses its content, which twilight takes for a gallery. The answer of a
/// radio group becomes the one of a menu.
fn adapt(value: &mut Value) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(adapt),
        Value::Object(object) => {
            let kind = object.get("type").and_then(Value::as_u64);
            if kind == Some(FOLDED) {
                object.remove("items");
            }
            if kind == Some(RADIO)
                && object.contains_key("custom_id")
                && let Some(chosen) = object.remove("value")
            {
                let chosen = if chosen.is_null() {
                    Vec::new()
                } else {
                    vec![chosen]
                };
                object.insert("type".to_string(), MENU.into());
                object.insert("values".to_string(), Value::Array(chosen));
            }
            object.values_mut().for_each(adapt);
        }
        _ => {}
    }
}
