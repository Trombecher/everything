use std::{
    convert::Infallible,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use everything::{
    knowledge::Knowledge,
    model::{Atom, AtomOrComposite, Object},
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};

use crate::{
    WebServerState,
    evaluate::Evaluation,
    wire::{
        JsonChangeStatementsRequest, JsonConstructionValuesRequest, JsonEvaluateResponse,
        JsonIteratorPage, JsonIteratorRequest, JsonIteratorToken, JsonObject, JsonValidationEvent,
        JsonValidationResponse,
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
    Json(json): Json<JsonObject>,
) -> Result<Json<Vec<JsonObject>>, (StatusCode, String)> {
    let object = Object::from(json);
    let object = AtomOrComposite::try_from(object).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "cannot query the properties of a construction".to_owned(),
        )
    })?;
    let knowledge = state.knowledge().await;
    let properties = knowledge.properties_of(&object).map(From::from).collect();

    Ok(Json(properties))
}

pub async fn construction_values_of_object(
    State(state): State<Arc<WebServerState>>,
    Json(request): Json<JsonConstructionValuesRequest>,
) -> Result<Json<Vec<JsonObject>>, (StatusCode, String)> {
    let object = Object::from(request.object);
    let constructor = Object::from(request.constructor);
    let knowledge = state.knowledge().await;
    let values = knowledge
        .query_construction_values(&object, constructor)
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                "cannot query the construction values of a construction".to_owned(),
            )
        })?
        .map(From::from)
        .collect();

    Ok(Json(values))
}

/// Evaluates the given object in the knowledge base and returns the result.
///
/// Objects that are not nodes evaluate to [`everything::model::Atom::UNDEFINED`].
/// If the result is a lazily computed set, the server stores an iterator for it
/// and returns a token instead of materializing the whole set.
pub async fn evaluate_object(
    State(state): State<Arc<WebServerState>>,
    Json(json): Json<JsonObject>,
) -> Json<JsonEvaluateResponse> {
    let object = Object::from(json);
    let knowledge = state.knowledge().await;

    let response = match crate::evaluate::evaluate_lazy(&object, &knowledge) {
        Evaluation::Object(object) => JsonEvaluateResponse::Object {
            object: object.into(),
        },
        Evaluation::Iterator(iterator) => JsonEvaluateResponse::Iterator {
            token: state.insert_lazy_iterator(iterator).await,
        },
    };

    Json(response)
}

/// Returns the next page of a lazy set iterator.
pub async fn iterator_values(
    State(state): State<Arc<WebServerState>>,
    Json(request): Json<JsonIteratorRequest>,
) -> Result<Json<JsonIteratorPage>, (StatusCode, String)> {
    let page = state
        .next_lazy_iterator_page(request.token, request.skip, request.limit)
        .await
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                "unknown lazy iterator token".to_owned(),
            )
        })?;

    Ok(Json(JsonIteratorPage {
        objects: page.objects.into_iter().map(From::from).collect(),
        exhausted: page.exhausted,
    }))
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
pub async fn change_statements(
    State(state): State<Arc<WebServerState>>,
    Json(request): Json<JsonChangeStatementsRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let add = request.add.into_iter().map(Object::from).collect();
    let remove = request.remove.into_iter().map(Object::from).collect();

    state
        .change_statements(Atom(request.atom.0), add, remove)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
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
