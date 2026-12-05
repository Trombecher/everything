#![allow(dead_code)]

use std::{net::SocketAddr, path::PathBuf};

use everything_db::PersistentKnowledge;
use everything_server::{
    BaseKnowledge, DEFAULT_MAX_BLOB_SIZE, KnowledgeServer, ServerOptions, seed_base_knowledge,
};
use tempfile::TempDir;
use tower_http::cors::CorsLayer;

/// An isolated knowledge server with its own temporary knowledge base.
pub struct TestServer {
    /// Kept alive so that the knowledge base file outlives the server.
    directory: TempDir,
    server: KnowledgeServer,
}

impl TestServer {
    /// Starts a server on an ephemeral loopback port with an empty knowledge base.
    pub async fn start() -> Self {
        Self::start_with(|_| {}).await
    }

    /// Starts a server whose knowledge base includes the base knowledge.
    ///
    /// Computations such as `properties_of(literal @1)` need the built-in node
    /// definitions to validate their operands.
    pub async fn start_with_base() -> Self {
        Self::start_with(|knowledge| {
            seed_base_knowledge(knowledge, BaseKnowledge::Base)
                .expect("the base knowledge is seeded");
        })
        .await
    }

    async fn start_with(seed: impl FnOnce(&mut PersistentKnowledge)) -> Self {
        let directory = tempfile::tempdir().expect("the temporary directory is created");
        let path = directory.path().join("knowledge.everything");

        let mut knowledge =
            PersistentKnowledge::load(&path, true).expect("the knowledge base is created");
        seed(&mut knowledge);

        let server = KnowledgeServer::serve(
            knowledge,
            ServerOptions {
                bind_address: SocketAddr::from(([127, 0, 0, 1], 0)),
                cors: CorsLayer::new(),
                max_blob_size: DEFAULT_MAX_BLOB_SIZE,
            },
        )
        .await
        .expect("the server starts");

        Self { directory, server }
    }

    /// The base URL of the server.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.server.port())
    }

    /// The path of the knowledge base file that the server is serving.
    pub fn path(&self) -> PathBuf {
        self.directory.path().join("knowledge.everything")
    }

    /// Shuts the server down.
    pub async fn shutdown(self) {
        self.server.shutdown().await.expect("the server shuts down");
    }
}
