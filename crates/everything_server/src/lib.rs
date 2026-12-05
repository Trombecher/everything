#![forbid(unsafe_code)]

mod base_knowledge;
mod blobs;
mod evaluate;
mod iterators;
mod routes_v1;
#[cfg(test)]
mod tests;
mod wire;

pub use base_knowledge::BaseKnowledge;
pub use blobs::BLOB_GARBAGE_GRACE_PERIOD;
pub use wire::{DslEvaluateResponse, DslIteratorPage, DslValues, JsonObject};

use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Router,
    routing::{get, post},
};
use everything::{
    compute::LazySetItems,
    knowledge::{Knowledge, Properties, Statement},
    model::{Atom, Object},
};
use everything_blobs::BlobStore;
use everything_db::{PersistentKnowledge, StatementChange};
use everything_dsl::{Aliases, KnowledgeDocument};
use iterators::{LazyIteratorPage, LazyIterators};
use tokio::{
    sync::{Mutex, oneshot},
    task::JoinHandle,
};
use tower_http::cors::CorsLayer;

/// The maximum size of a blob that the server accepts when no other limit is
/// configured: 256 MiB.
pub const DEFAULT_MAX_BLOB_SIZE: u64 = 256 * 1024 * 1024;

/// Options for starting the knowledge server.
pub struct ServerOptions {
    pub bind_address: SocketAddr,
    /// The cross-origin policy the server applies.
    ///
    /// The policy belongs to the caller: a browser client needs its own origin
    /// allowed, a native client needs no CORS at all. Pass
    /// [`CorsLayer::new`] when no browser client is involved, or a permissive
    /// layer for an unauthenticated, localhost-bound development server.
    pub cors: CorsLayer,
    /// The maximum size of a blob in bytes. A larger upload is rejected with
    /// `413 Payload Too Large` and stores nothing.
    pub max_blob_size: u64,
}

pub(crate) struct WebServerState {
    pub persistant_knowledge: Mutex<PersistentKnowledge>,
    lazy_iterators: Mutex<LazyIterators>,
    blobs: Mutex<BlobStore>,
    max_blob_size: u64,
}

impl WebServerState {
    pub fn new(knowledge: PersistentKnowledge, max_blob_size: u64) -> Self {
        Self {
            blobs: Mutex::new(BlobStore::new(blob_store_path(knowledge.path()))),
            persistant_knowledge: Mutex::new(knowledge),
            lazy_iterators: Mutex::new(LazyIterators::default()),
            max_blob_size,
        }
    }
}

/// Returns the blob directory that belongs to a knowledge base file.
///
/// The suffix is appended to the full file name, so
/// `knowledge.everything` is served from `knowledge.everything.blobs`, like the
/// existing `.compacting` file.
fn blob_store_path(knowledge_path: &Path) -> PathBuf {
    let mut path = knowledge_path.as_os_str().to_owned();
    path.push(".blobs");

    PathBuf::from(path)
}

impl WebServerState {
    pub async fn knowledge(&self) -> Knowledge {
        self.persistant_knowledge.lock().await.knowledge().clone()
    }

    /// Stores a lazy set iterator and the aliases to print its pages with, and
    /// returns its token.
    pub async fn insert_lazy_iterator(&self, iterator: LazySetItems, aliases: Aliases) -> u64 {
        self.lazy_iterators.lock().await.insert(iterator, aliases)
    }

    /// Returns the next page of the lazy set iterator with the given token.
    pub async fn next_lazy_iterator_page(
        &self,
        token: u64,
        skip: usize,
        limit: usize,
    ) -> Option<LazyIteratorPage> {
        self.lazy_iterators
            .lock()
            .await
            .next_page(token, skip, limit)
    }

    /// Deletes the lazy set iterator with the given token.
    pub async fn delete_lazy_iterator(&self, token: u64) -> bool {
        self.lazy_iterators.lock().await.delete(token)
    }

    pub async fn path(&self) -> PathBuf {
        self.persistant_knowledge.lock().await.path().to_path_buf()
    }

    /// Returns a cloned handle to the store of the served knowledge base.
    ///
    /// The clone is independent of the state lock, so the caller may hold it
    /// across I/O awaits. Handlers use it together with [`Self::max_blob_size`].
    pub async fn blobs(&self) -> BlobStore {
        self.blobs.lock().await.clone()
    }

    /// The maximum size of a blob that this server accepts.
    pub fn max_blob_size(&self) -> u64 {
        self.max_blob_size
    }

    /// Replaces the served knowledge base and the blob store that belongs to it.
    pub async fn set_knowledge(&self, knowledge: PersistentKnowledge) {
        let blobs = BlobStore::new(blob_store_path(knowledge.path()));

        *self.blobs.lock().await = blobs;
        *self.persistant_knowledge.lock().await = knowledge;
    }

    /// Changes the values of the given atom in one batch.
    ///
    /// All objects are canonicalized before they are compared with the current
    /// values, so aliases such as the empty text and the empty set refer to the
    /// same statement. Removals are applied before additions, so an object that
    /// occurs in both lists remains a value of the atom.
    pub async fn change_statements(
        &self,
        atom: Atom,
        add: Vec<Object>,
        remove: Vec<Object>,
    ) -> Result<(), everything_db::Error> {
        let mut persistant_knowledge = self.persistant_knowledge.lock().await;
        let current = persistant_knowledge.knowledge().properties_of_atom(&atom);
        let (adds, removes) = pending_statement_changes(atom, add, remove, &current);

        if adds.is_empty() && removes.is_empty() {
            return Ok(());
        }

        let mut changes = Vec::with_capacity(adds.len() + removes.len());
        for statement in &removes {
            changes.push(StatementChange::Remove(statement));
        }
        for statement in &adds {
            changes.push(StatementChange::Add(statement));
        }

        persistant_knowledge.store(changes.into_iter())
    }

    /// Adds every statement of the given base knowledge to the knowledge base.
    ///
    /// Unlike [`seed_base_knowledge`], this does not require an empty knowledge
    /// base. Statements that are already present are not stored again, so
    /// adding a base knowledge multiple times is a no-op.
    pub async fn add_base_knowledge(
        &self,
        base: BaseKnowledge,
    ) -> Result<(), everything_db::Error> {
        let document = KnowledgeDocument {
            additions: statements_of(base.knowledge()),
            ..KnowledgeDocument::default()
        };

        self.apply_knowledge_document(&document).await
    }

    /// Applies a compiled knowledge document in one batch.
    ///
    /// Removals are applied before additions, and both are reduced to the
    /// statements that actually change the knowledge, so applying the same
    /// document twice is a no-op. All statements are stored in one write.
    pub async fn apply_knowledge_document(
        &self,
        document: &everything_dsl::KnowledgeDocument,
    ) -> Result<(), everything_db::Error> {
        let mut persistant_knowledge = self.persistant_knowledge.lock().await;

        // Group the changes by atom so that the canonicalization and the
        // no-op detection of `pending_statement_changes` apply per subject.
        let mut by_atom: BTreeMap<Atom, (Vec<Object>, Vec<Object>)> = BTreeMap::new();

        for statement in &document.removals {
            by_atom
                .entry(statement.atom)
                .or_default()
                .1
                .push(statement.object.clone());
        }

        for statement in &document.additions {
            by_atom
                .entry(statement.atom)
                .or_default()
                .0
                .push(statement.object.clone());
        }

        let mut additions = Vec::new();
        let mut removals = Vec::new();

        for (atom, (add, remove)) in by_atom {
            let current = persistant_knowledge.knowledge().properties_of_atom(&atom);
            let (adds, removes) = pending_statement_changes(atom, add, remove, &current);

            additions.extend(adds);
            removals.extend(removes);
        }

        if additions.is_empty() && removals.is_empty() {
            return Ok(());
        }

        let mut changes = Vec::with_capacity(additions.len() + removals.len());
        for statement in &removals {
            changes.push(StatementChange::Remove(statement));
        }
        for statement in &additions {
            changes.push(StatementChange::Add(statement));
        }

        persistant_knowledge.store(changes.into_iter())
    }

    pub async fn compact(&self) -> Result<(), everything_db::Error> {
        self.persistant_knowledge.lock().await.compact()
    }

    /// Removes every statement from the knowledge base.
    pub async fn clear(&self) -> Result<(), everything_db::Error> {
        let mut persistant_knowledge = self.persistant_knowledge.lock().await;
        let knowledge = persistant_knowledge.knowledge();
        let statements = knowledge
            .clone()
            .known_atoms()
            .flat_map(|atom| {
                knowledge
                    .properties_of_atom(&atom)
                    .into_iter()
                    .map(move |object| Statement { atom, object })
            })
            .collect::<Vec<_>>();

        persistant_knowledge.store(statements.iter().map(StatementChange::Remove))
    }
}

/// Computes the statements to add and remove for a batch change.
///
/// This is where the non-canonical frontend objects meet the canonical model:
/// both lists are reduced to canonical objects first, and an object that occurs
/// in both lists is treated as added. The returned additions and removals are
/// disjoint, so applying them in any order yields the same result.
fn pending_statement_changes(
    atom: Atom,
    add: Vec<Object>,
    remove: Vec<Object>,
    current: &Properties,
) -> (Vec<Statement>, Vec<Statement>) {
    let add = add.into_iter().collect::<BTreeSet<_>>();
    let mut remove = remove.into_iter().collect::<BTreeSet<_>>();
    remove.retain(|object| !add.contains(object));

    let adds = add
        .into_iter()
        .filter(|object| !current.has(object))
        .map(|object| Statement { atom, object })
        .collect();
    let removes = remove
        .into_iter()
        .filter(|object| current.has(object))
        .map(|object| Statement { atom, object })
        .collect();

    (adds, removes)
}

/// Returns every statement of the given knowledge.
fn statements_of(knowledge: &Knowledge) -> Vec<Statement> {
    knowledge
        .clone()
        .known_atoms()
        .flat_map(|atom| {
            knowledge
                .properties_of_atom(&atom)
                .into_iter()
                .map(move |object| Statement { atom, object })
        })
        .collect()
}

/// Returns a warning for a knowledge base whose uncommitted tail was discarded
/// during loading, if any.
#[must_use]
pub fn recovery_warning(knowledge: &PersistentKnowledge) -> Option<String> {
    knowledge.recovery().map(|recovery| {
        format!(
            "discarded {} bytes of uncommitted changes at the end of {}",
            recovery.discarded_bytes,
            knowledge.path().display()
        )
    })
}

/// Writes the given base knowledge into an empty persistent knowledge base.
///
/// Does nothing if the knowledge base is not empty.
pub fn seed_base_knowledge(
    knowledge: &mut PersistentKnowledge,
    base: BaseKnowledge,
) -> Result<(), everything_db::Error> {
    if knowledge.knowledge().clone().known_atoms().next().is_some() {
        return Ok(());
    }

    // Collect before borrowing `knowledge` mutably for `store`.
    let statements = statements_of(base.knowledge());

    knowledge.store(statements.iter().map(StatementChange::Add))
}

pub struct KnowledgeServer {
    shutdown_trigger: Option<oneshot::Sender<()>>,
    task: JoinHandle<Result<(), std::io::Error>>,
    state: Arc<WebServerState>,
    port: u16,
}

impl KnowledgeServer {
    /// Starts the knowledge server with the given options.
    pub async fn serve(
        knowledge: PersistentKnowledge,
        options: ServerOptions,
    ) -> std::io::Result<Self> {
        let state = Arc::new(WebServerState::new(knowledge, options.max_blob_size));

        let app = Router::new()
            .route(
                "/api/v1/blobs",
                get(blobs::list_blobs).post(blobs::upload_blob),
            )
            .route(
                "/api/v1/blobs/{id}",
                get(blobs::get_blob).head(blobs::head_blob),
            )
            .route("/api/v1/collectGarbage", post(blobs::collect_garbage))
            .route(
                "/api/v1/servingPath",
                get(routes_v1::serving_knowledge_base_path),
            )
            .route("/api/v1/knownAtoms", get(routes_v1::known_atoms))
            .route("/api/v1/evaluate", post(routes_v1::evaluate_object))
            .route("/api/v1/iteratorValues", post(routes_v1::iterator_values))
            .route("/api/v1/deleteIterator", post(routes_v1::delete_iterator))
            .route("/api/v1/valuesOf", post(routes_v1::properties_of_object))
            .route(
                "/api/v1/constructionValues",
                post(routes_v1::construction_values_of_object),
            )
            .route(
                "/api/v1/changeStatements",
                post(routes_v1::change_statements),
            )
            .route(
                "/api/v1/addBaseKnowledgeWithNames",
                post(routes_v1::add_base_knowledge_with_names),
            )
            .route("/api/v1/validate", post(routes_v1::validate_knowledge))
            .route("/api/v1/compact", post(routes_v1::compact))
            .route("/api/v1/clear", post(routes_v1::clear))
            .layer(options.cors)
            .with_state(Arc::clone(&state));

        let listener = tokio::net::TcpListener::bind(options.bind_address).await?;
        let bound_to_port = listener.local_addr()?.port();

        let (shutdown_trigger, shutdown_reader) = oneshot::channel();

        let task = tokio::spawn(async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = shutdown_reader.await;
                })
                .await
        });

        Ok(Self {
            shutdown_trigger: Some(shutdown_trigger),
            task,
            state,
            port: bound_to_port,
        })
    }

    /// The port the server is listening on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The path of the knowledge base the server is currently serving.
    pub async fn path(&self) -> PathBuf {
        self.state.path().await
    }

    /// Replaces the knowledge base the server is serving.
    pub async fn set_knowledge(&self, knowledge: PersistentKnowledge) {
        self.state.set_knowledge(knowledge).await;
    }

    pub async fn shutdown(mut self) -> std::io::Result<()> {
        if let Some(tx) = self.shutdown_trigger.take() {
            let _ = tx.send(());
        }

        self.task.await.map_err(std::io::Error::other)?
    }
}
