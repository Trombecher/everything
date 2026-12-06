use std::{
    convert::Infallible,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::{Body, Bytes},
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use everything::{
    knowledge::Knowledge,
    model::{Atom, AtomOrComposite, Composite, CompositeApi, Construction, Object},
};
use everything_dsl::{Aliases, Parsed, parse_knowledge, parse_object, print_object};
use serde::de::DeserializeOwned;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};
use ulid::Ulid;

use crate::{
    BaseKnowledge, WebServerState,
    evaluate::Evaluation,
    wire::{
        DslEvaluateResponse, DslIteratorPage, DslValues, JsonAddBaseKnowledgeRequest,
        JsonChangeStatementsRequest, JsonConstructionValuesRequest, JsonEvaluateResponse,
        JsonIteratorPage, JsonIteratorRequest, JsonIteratorToken, JsonObject, JsonValidationEvent,
        JsonValidationResponse, ObjectFormat,
    },
};

pub async fn serving_knowledge_base_path(
    State(state): State<Arc<WebServerState>>,
) -> impl IntoResponse {
    state
        .path()
        .await
        .into_string()
        .expect("cannot convert pathbuf to string")
}

pub async fn properties_of_object(
    State(state): State<Arc<WebServerState>>,
    format: ObjectFormat,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let knowledge = state.knowledge().await;
    let aliases = Aliases::with_known_atoms();
    let Parsed {
        value: object,
        aliases,
    } = input_object(&body, format, &aliases, &knowledge)?;
    let object = AtomOrComposite::try_from(object).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "cannot query the properties of a construction".to_owned(),
        )
    })?;
    let properties = knowledge.properties_of(&object).collect::<Vec<_>>();

    Ok(match format {
        ObjectFormat::Json => Json(
            properties
                .into_iter()
                .map(JsonObject::from)
                .collect::<Vec<_>>(),
        )
        .into_response(),
        ObjectFormat::Dsl => Json(DslValues {
            values: print_values(&properties, &aliases),
        })
        .into_response(),
    })
}

pub async fn construction_values_of_object(
    State(state): State<Arc<WebServerState>>,
    format: ObjectFormat,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let knowledge = state.knowledge().await;
    let aliases = Aliases::with_known_atoms();
    let (object, constructor, aliases) = match format {
        ObjectFormat::Json => {
            let request: JsonConstructionValuesRequest = json_body(&body)?;

            (
                Object::from(request.object),
                Object::from(request.constructor),
                aliases,
            )
        }
        ObjectFormat::Dsl => {
            let Parsed {
                value,
                aliases: parsed_aliases,
            } = input_object(&body, format, &aliases, &knowledge)?;
            let (object, constructor) = decode_list_pair(value)?;

            (object, constructor, parsed_aliases)
        }
    };
    let values = knowledge
        .query_construction_values(&object, constructor)
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                "cannot query the construction values of a construction".to_owned(),
            )
        })?
        .collect::<Vec<_>>();

    Ok(match format {
        ObjectFormat::Json => {
            Json(values.into_iter().map(JsonObject::from).collect::<Vec<_>>()).into_response()
        }
        ObjectFormat::Dsl => Json(DslValues {
            values: print_values(&values, &aliases),
        })
        .into_response(),
    })
}

/// Evaluates the given object in the knowledge base and returns the result.
///
/// Objects that are not nodes evaluate to [`everything::model::Atom::UNDEFINED`].
/// If the result is a lazily computed set, the server stores an iterator for it
/// and returns a token instead of materializing the whole set.
///
/// The response is JSON in both formats. Only the payload type differs: in DSL
/// mode the result object or the page is the printed Agent Text instead of the
/// lossless JSON representation.
pub async fn evaluate_object(
    State(state): State<Arc<WebServerState>>,
    format: ObjectFormat,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let knowledge = state.knowledge().await;
    let aliases = Aliases::with_known_atoms();
    let Parsed {
        value: object,
        aliases,
    } = input_object(&body, format, &aliases, &knowledge)?;

    let response = match crate::evaluate::evaluate_lazy(&object, &knowledge) {
        Evaluation::Object(object) => match format {
            ObjectFormat::Json => Json(JsonEvaluateResponse::Object {
                object: object.into(),
            })
            .into_response(),
            ObjectFormat::Dsl => Json(DslEvaluateResponse::Object {
                object: print_object(&object, &aliases),
            })
            .into_response(),
        },
        Evaluation::Iterator(iterator) => {
            let token = state.insert_lazy_iterator(iterator, aliases).await;
            match format {
                ObjectFormat::Json => {
                    Json(JsonEvaluateResponse::Iterator { token }).into_response()
                }
                ObjectFormat::Dsl => Json(DslEvaluateResponse::Iterator { token }).into_response(),
            }
        }
    };

    Ok(response)
}

/// Returns the next page of a lazy set iterator.
///
/// The request body is JSON in both formats because it carries no object data.
/// In DSL mode the page is the printed Agent Text and `exhausted` reports
/// whether the iterator has no more values.
pub async fn iterator_values(
    State(state): State<Arc<WebServerState>>,
    format: ObjectFormat,
    body: Bytes,
) -> Result<Response, (StatusCode, String)> {
    let request: JsonIteratorRequest = json_body(&body)?;
    let page = state
        .next_lazy_iterator_page(request.token, request.skip, request.limit)
        .await
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                "unknown lazy iterator token".to_owned(),
            )
        })?;

    Ok(match format {
        ObjectFormat::Json => Json(JsonIteratorPage {
            objects: page.objects.into_iter().map(From::from).collect(),
            exhausted: page.exhausted,
        })
        .into_response(),
        ObjectFormat::Dsl => Json(DslIteratorPage {
            objects: print_values(&page.objects, &page.aliases),
            exhausted: page.exhausted,
        })
        .into_response(),
    })
}

/// Deletes a lazy set iterator.
///
/// Deleting an unknown iterator is not an error, so that clients can
/// unconditionally clean up iterators.
pub async fn delete_iterator(
    State(state): State<Arc<WebServerState>>,
    Json(request): Json<JsonIteratorToken>,
) -> StatusCode {
    state.delete_lazy_iterator(request.token).await;

    StatusCode::NO_CONTENT
}

pub async fn known_atoms(State(state): State<Arc<WebServerState>>) -> Json<Vec<String>> {
    let knowledge = state.knowledge().await;

    Json(
        knowledge
            .known_atoms()
            .map(|atom| atom.0.to_string())
            .collect(),
    )
}

/// Changes the values of one atom in a single batch.
///
/// Removals are applied before additions, so an object that occurs in both
/// lists remains a value of the atom. This also makes the request idempotent.
///
/// In DSL mode the body is a knowledge document: one or more `add` and `remove`
/// lines (§6 of the Agent Text Format). Because every line names its atom, one
/// request may change several atoms, and the whole document is stored in one
/// batch.
pub async fn change_statements(
    State(state): State<Arc<WebServerState>>,
    format: ObjectFormat,
    body: Bytes,
) -> Result<StatusCode, (StatusCode, String)> {
    match format {
        ObjectFormat::Json => {
            let request: JsonChangeStatementsRequest = json_body(&body)?;
            let add = request.add.into_iter().map(Object::from).collect();
            let remove = request.remove.into_iter().map(Object::from).collect();

            state
                .change_statements(Atom(request.atom.0), add, remove)
                .await
                .map_err(internal_error)?;
        }
        ObjectFormat::Dsl => {
            let knowledge = state.knowledge().await;
            let aliases = Aliases::with_known_atoms();
            let source = text_body(&body)?;
            let document =
                parse_knowledge(source, &aliases, &knowledge, || Atom(Ulid::generate().0))
                    .map(|parsed| parsed.value)
                    .map_err(|error| dsl_error(source, &error))?;

            state
                .apply_knowledge_document(&document)
                .await
                .map_err(internal_error)?;
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Adds base knowledge to the served knowledge base.
///
/// The request body selects the variant with `withNames`; the field defaults to
/// `false`, which adds the minimal base knowledge that is required for a valid
/// knowledge base. With `true` the optional base knowledge with names is added
/// instead, which is a superset that also names every built-in atom.
///
/// Existing statements are kept, so this works on a non-empty knowledge base.
/// Statements that are already present are not added again, so applying the
/// base multiple times is a no-op.
pub async fn add_base_knowledge(
    State(state): State<Arc<WebServerState>>,
    body: Bytes,
) -> Result<StatusCode, (StatusCode, String)> {
    let request: JsonAddBaseKnowledgeRequest = json_body(&body)?;
    let base = if request.with_names {
        BaseKnowledge::WithNames
    } else {
        BaseKnowledge::Base
    };

    state
        .add_base_knowledge(base)
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

/// Returns the object denoted by a request body together with the aliases its
/// response is printed with.
///
/// In JSON mode the body is a [`JsonObject`] and only the built-in names are
/// available. In DSL mode it is one object document, and the returned aliases
/// are the request's: the supplied table plus the document's definitions.
fn input_object(
    body: &[u8],
    format: ObjectFormat,
    aliases: &Aliases,
    knowledge: &Knowledge,
) -> Result<Parsed<Object>, (StatusCode, String)> {
    match format {
        ObjectFormat::Json => Ok(Parsed {
            value: Object::from(json_body::<JsonObject>(body)?),
            aliases: Aliases::with_known_atoms(),
        }),
        ObjectFormat::Dsl => {
            let source = text_body(body)?;

            parse_object(source, aliases, knowledge, || Atom(Ulid::generate().0))
                .map_err(|error| dsl_error(source, &error))
        }
    }
}

fn json_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, (StatusCode, String)> {
    serde_json::from_slice(body).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid JSON body: {error}"),
        )
    })
}

fn text_body(body: &[u8]) -> Result<&str, (StatusCode, String)> {
    std::str::from_utf8(body).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("the body is not UTF-8: {error}"),
        )
    })
}

/// Renders a compilation error in the source it came from.
fn dsl_error(source: &str, error: &everything_dsl::Error) -> (StatusCode, String) {
    let line = source
        .lines()
        .nth(error.position.line.saturating_sub(1))
        .unwrap_or_default();
    let caret = format!("{}^", " ".repeat(error.position.column.saturating_sub(1)));

    (
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("{error}\n{line}\n{caret}"),
    )
}

/// Decodes the two-element list that carries a pair of objects in DSL mode.
fn decode_list_pair(object: Object) -> Result<(Object, Object), (StatusCode, String)> {
    let items = list_items(object).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            "expected a two-element list `[object, constructor]`".to_owned(),
        )
    })?;

    match items.as_slice() {
        [object, constructor] => Ok((object.clone(), constructor.clone())),
        _ => Err((
            StatusCode::BAD_REQUEST,
            "expected a two-element list `[object, constructor]`".to_owned(),
        )),
    }
}

/// Reads a list as its items, or returns `None` if `object` is not a list.
fn list_items(mut object: Object) -> Option<Vec<Object>> {
    let mut items = Vec::new();

    loop {
        let Object::Composite(composite) = object else {
            return None;
        };
        let mut item = None;
        let mut tail = None;

        for member in composite {
            let Object::Construction(Construction { constructor, value }) = member else {
                return None;
            };

            match constructor.as_ref() {
                Object::Atom(atom) if *atom == Atom::LIST_ITEM && item.is_none() => {
                    item = Some(*value);
                }
                Object::Atom(atom) if *atom == Atom::LIST_TAIL && tail.is_none() => {
                    tail = Some(*value);
                }
                _ => return None,
            }
        }

        items.push(item?);
        let tail = tail?;

        if matches!(&tail, Object::Composite(composite) if composite.size() == 0) {
            return Some(items);
        }

        object = tail;
    }
}

/// Prints a collection of values as a canonical set.
fn print_values(values: &[Object], aliases: &Aliases) -> String {
    print_object(
        &Object::Composite(Composite::from_set_items(values)),
        aliases,
    )
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

/// Validates the complete knowledge and streams every diagnostic detail of
/// the first violation that was found.
///
/// Validation evaluates the constraints declared by the knowledge itself, so
/// it can be as expensive as arbitrary computation. The response is a stream
/// of newline-delimited JSON events: zero or more progress events, followed by
/// a finished event that carries the validation result. It is still a regular
/// `200 OK`: an invalid knowledge is a successful validation with a negative
/// verdict, not a failed request.
pub async fn validate_knowledge(State(state): State<Arc<WebServerState>>) -> impl IntoResponse {
    let knowledge = state.knowledge().await;
    let statement_count = knowledge.statement_count();
    let (sender, receiver) = unbounded_channel();

    // Validation is synchronous and CPU-bound, so it must not run on an async
    // worker thread. Dropping the join handle detaches the task: if the client
    // disconnects, the progress events are dropped and validation finishes on
    // its own.
    tokio::task::spawn_blocking(move || {
        let mut reporter = ValidationProgressReporter::new(sender);
        reporter.report_initial(statement_count);

        let response =
            validation_response_with_progress(&knowledge, statement_count, |validated, total| {
                reporter.report(validated, total);
            });

        reporter.finish(response);
    });

    let body = Body::from_stream(UnboundedReceiverStream::new(receiver).map(|event| {
        let mut line = serde_json::to_vec(&event).expect("a validation event serializes");
        line.push(b'\n');

        Ok::<_, Infallible>(line)
    }));

    (
        [
            (header::CONTENT_TYPE, "application/x-ndjson"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
}

/// Sends validation progress events without flooding the stream.
///
/// Progress is reported when the first statement is validated and then at most
/// once per [`Self::BATCH_SIZE`] statements or [`Self::INTERVAL`], whichever
/// comes first. The final statement is always reported.
struct ValidationProgressReporter {
    sender: UnboundedSender<JsonValidationEvent>,
    last_validated: u64,
    last_sent: Instant,
}

impl ValidationProgressReporter {
    const BATCH_SIZE: u64 = 64;
    const INTERVAL: Duration = Duration::from_millis(50);

    fn new(sender: UnboundedSender<JsonValidationEvent>) -> Self {
        Self {
            sender,
            last_validated: 0,
            last_sent: Instant::now(),
        }
    }

    fn send(&self, event: JsonValidationEvent) {
        // The client may have disconnected.
        let _ = self.sender.send(event);
    }

    fn report_initial(&mut self, total: u64) {
        self.send(JsonValidationEvent::Progress {
            validated: 0,
            total,
        });
        self.last_sent = Instant::now();
    }

    fn report(&mut self, validated: u64, total: u64) {
        let is_final = validated == total;
        let is_batch_complete = validated - self.last_validated >= Self::BATCH_SIZE;

        if is_final || is_batch_complete || self.last_sent.elapsed() >= Self::INTERVAL {
            self.last_validated = validated;
            self.last_sent = Instant::now();
            self.send(JsonValidationEvent::Progress { validated, total });
        }
    }

    fn finish(self, result: JsonValidationResponse) {
        self.send(JsonValidationEvent::Finished { result });
    }
}

#[cfg(test)]
pub(super) fn validation_response(knowledge: &Knowledge) -> JsonValidationResponse {
    validation_response_with_progress(knowledge, knowledge.statement_count(), |_, _| {})
}

fn validation_response_with_progress(
    knowledge: &Knowledge,
    statement_count: u64,
    on_progress: impl FnMut(u64, u64),
) -> JsonValidationResponse {
    match knowledge.is_valid_with_progress(on_progress) {
        Ok(()) => JsonValidationResponse::Valid { statement_count },
        Err(error) => JsonValidationResponse::Invalid {
            statement_count,
            error: error.into(),
        },
    }
}

pub async fn compact(
    State(state): State<Arc<WebServerState>>,
) -> Result<StatusCode, (StatusCode, String)> {
    state
        .compact()
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}

/// Removes every statement from the knowledge.
pub async fn clear(
    State(state): State<Arc<WebServerState>>,
) -> Result<StatusCode, (StatusCode, String)> {
    state
        .clear()
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}
