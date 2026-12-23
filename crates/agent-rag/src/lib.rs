//! Retrieval over a Qdrant collection.
//!
//! The index is a Rig vector store, so it can also be attached to the agent
//! as dynamic context. [`QdrantRetriever`] implements the
//! `agent_core::ports::Retriever` port on top of it.

use agent_core::PortError;
use agent_core::ports::{Passage, Retriever};
use qdrant_client::Qdrant;
use qdrant_client::qdrant::{
    CreateCollectionBuilder, Distance, QueryPointsBuilder, VectorParamsBuilder,
};
use rig::DynModel;
use rig::operation::Embedding;
use rig::vector_store::VectorStoreIndex;
use rig::vector_store::request::VectorSearchRequest;
use rig_qdrant::QdrantVectorStore;
use serde::Deserialize;

const QDRANT: &str = "qdrant";

/// Where the index lives and how its vectors are shaped.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RagConfig {
    /// Qdrant endpoint, for example `http://localhost:6334`.
    pub url: String,
    /// Collection name.
    pub collection: String,
    /// Vector size; must match the embedding model.
    pub dimensions: u64,
    /// The payload field that holds a passage's text.
    #[serde(default = "default_text_field")]
    pub text_field: String,
}

fn default_text_field() -> String {
    "text".to_owned()
}

/// A Qdrant collection searched through a Rig embedding model.
pub struct QdrantRetriever {
    store: QdrantVectorStore,
    text_field: String,
}

impl QdrantRetriever {
    /// Connect, creating the collection (cosine distance) when it is absent.
    pub async fn connect(
        config: &RagConfig,
        embedding: impl Into<DynModel<Embedding>>,
    ) -> Result<Self, PortError> {
        let client = Qdrant::from_url(&config.url)
            .build()
            .map_err(|error| PortError::backend(QDRANT, error))?;

        let exists = client
            .collection_exists(&config.collection)
            .await
            .map_err(|error| PortError::backend(QDRANT, error))?;
        if !exists {
            client
                .create_collection(
                    CreateCollectionBuilder::new(&config.collection).vectors_config(
                        VectorParamsBuilder::new(config.dimensions, Distance::Cosine),
                    ),
                )
                .await
                .map_err(|error| PortError::backend(QDRANT, error))?;
        }

        let query = QueryPointsBuilder::new(&config.collection).with_payload(true);
        Ok(Self {
            store: QdrantVectorStore::new(client, embedding, query.build()),
            text_field: config.text_field.clone(),
        })
    }

    /// The Rig vector store, for attaching to an agent as dynamic context.
    #[must_use]
    pub fn store(&self) -> &QdrantVectorStore {
        &self.store
    }
}

impl Retriever for QdrantRetriever {
    async fn search(&self, query: &str, top_k: u32) -> Result<Vec<Passage>, PortError> {
        let request = VectorSearchRequest::builder()
            .query(query)
            .samples(u64::from(top_k))
            .build();
        let results = self
            .store
            .top_n::<serde_json::Value>(request)
            .await
            .map_err(|error| PortError::backend(QDRANT, error))?;

        Ok(results
            .into_iter()
            .map(|result| {
                let text = result
                    .document
                    .get(&self.text_field)
                    .and_then(serde_json::Value::as_str)
                    .map_or_else(|| result.document.to_string(), str::to_owned);
                Passage {
                    id: result.id,
                    text,
                    score: result.score,
                }
            })
            .collect())
    }
}
