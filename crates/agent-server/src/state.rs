//! Shared server state, built once at boot.

use std::fs;
use std::sync::Arc;

use agent_a2a::CardSpec;
use agent_core::AgentCard;
use agent_core::ports::StructuredStore;
use agent_core::wire::{AgentStatus, BackendStatus, SkillSummary};
use agent_data::{PostgresStore, ScyllaStore};
use agent_mcp::McpCatalog;
use agent_memory::{LOCAL, TIKV, TikvMemory};
use agent_objects::ObjectBucket;
use agent_rag::QdrantRetriever;
use agent_runtime::{AgentHandle, ConversationMemory, RuntimeConfig, assemble, embedding_model};
use agent_skills::SkillSet;
use anyhow::Context;
use rig_memory::MemoryStore;

use crate::settings::Settings;

/// The backends the agent is wired to. Held for the life of the process so
/// their connections stay open; the agent's own work uses them directly.
pub struct Backends {
    /// TiKV memory, when `TIKV_PD_ENDPOINTS` is set.
    pub memory: Option<TikvMemory>,
    /// The MCP catalog.
    pub mcp: McpCatalog,
    /// The retrieval index, when `QDRANT_URL` is set.
    pub rag: Option<QdrantRetriever>,
    /// The object bucket, when `OBJECTS_ENDPOINT` is set.
    pub objects: Option<ObjectBucket>,
    /// ScyllaDB, when `SCYLLA_NODES` is set.
    pub scylla: Option<ScyllaStore>,
    /// Postgres, when `DATABASE_URL` is set.
    pub postgres: Option<PostgresStore>,
}

/// Everything a request handler needs.
pub struct Inner {
    /// The assembled agent.
    pub agent: AgentHandle,
    /// The published agent card.
    pub card: AgentCard,
    /// The loaded skills.
    pub skills: SkillSet,
    /// The deployment's environment label.
    pub environment: String,
    /// Connected backends.
    pub backends: Backends,
}

/// Cheaply cloneable handle to [`Inner`].
#[derive(Clone)]
pub struct AppState(Arc<Inner>);

impl std::ops::Deref for AppState {
    type Target = Inner;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AppState {
    /// Load skills and the card, connect every configured backend, and
    /// assemble the agent. Any failure stops the boot with its cause.
    pub async fn boot(settings: &Settings) -> anyhow::Result<Self> {
        let skills = SkillSet::load_dir(&settings.skills_dir)
            .with_context(|| format!("loading skills from `{}`", settings.skills_dir.display()))?;

        let card_text = fs::read_to_string(&settings.agent_card)
            .with_context(|| format!("reading `{}`", settings.agent_card.display()))?;
        let card = CardSpec::compile(
            &card_text,
            &settings.agent_card.display().to_string(),
            &skills,
        )?;

        let memory = if settings.tikv_pd_endpoints.is_empty() {
            tracing::warn!("TIKV_PD_ENDPOINTS is unset: memory is in-process and will not persist");
            None
        } else {
            Some(TikvMemory::connect(settings.tikv_pd_endpoints.clone()).await?)
        };
        let conversations = match &memory {
            Some(tikv) => ConversationMemory::Tikv(tikv.conversations()),
            None => ConversationMemory::Local(MemoryStore::default()),
        };

        let mcp = McpCatalog::connect(&settings.mcp_servers).await?;
        let mcp_tools = mcp.tools().await?;

        let rag = match &settings.rag {
            Some((config, model)) => {
                let dimensions = usize::try_from(config.dimensions)
                    .context("EMBEDDING_DIMENSIONS is too large")?;
                let embedding = embedding_model(model, dimensions)?;
                Some(QdrantRetriever::connect(config, embedding).await?)
            }
            None => None,
        };

        let objects = settings
            .objects
            .as_ref()
            .map(ObjectBucket::connect)
            .transpose()?;

        let scylla = if settings.scylla_nodes.is_empty() {
            None
        } else {
            Some(ScyllaStore::connect(&settings.scylla_nodes).await?)
        };
        let postgres = match &settings.database_url {
            Some(url) => Some(PostgresStore::connect(url, 5).await?),
            None => None,
        };

        let config = RuntimeConfig::from_env()?;
        let agent = assemble(
            &config,
            &skills,
            settings.services.clone(),
            mcp_tools,
            conversations,
        )?;

        Ok(Self(Arc::new(Inner {
            agent,
            card,
            skills,
            environment: settings.environment.clone(),
            backends: Backends {
                memory,
                mcp,
                rag,
                objects,
                scylla,
                postgres,
            },
        })))
    }

    /// The status page's data. Structured stores are pinged, so `connected`
    /// reflects the connection now, not at boot.
    pub async fn status(&self) -> AgentStatus {
        let backends = &self.backends;
        let mut report = vec![
            BackendStatus {
                port: "memory".to_owned(),
                backend: if backends.memory.is_some() {
                    TIKV
                } else {
                    LOCAL
                }
                .to_owned(),
                connected: true,
            },
            BackendStatus {
                port: "mcp".to_owned(),
                backend: if backends.mcp.is_empty() {
                    "none".to_owned()
                } else {
                    backends.mcp.servers().collect::<Vec<_>>().join(", ")
                },
                connected: !backends.mcp.is_empty(),
            },
            BackendStatus {
                port: "rag".to_owned(),
                backend: "qdrant".to_owned(),
                connected: backends.rag.is_some(),
            },
            BackendStatus {
                port: "objects".to_owned(),
                backend: backends
                    .objects
                    .as_ref()
                    .map_or("rustfs", ObjectBucket::backend)
                    .to_owned(),
                connected: backends.objects.is_some(),
            },
        ];
        report.push(BackendStatus {
            port: "data".to_owned(),
            backend: "scylladb".to_owned(),
            connected: match &backends.scylla {
                Some(store) => store.ping().await.is_ok(),
                None => false,
            },
        });
        report.push(BackendStatus {
            port: "data".to_owned(),
            backend: "postgres".to_owned(),
            connected: match &backends.postgres {
                Some(store) => store.ping().await.is_ok(),
                None => false,
            },
        });

        AgentStatus {
            name: self.agent.name().to_string(),
            environment: self.environment.clone(),
            provider: self.agent.provider().as_str().to_owned(),
            model: self.agent.model().to_owned(),
            skills: self
                .skills
                .iter()
                .map(|skill| SkillSummary {
                    id: skill.id().to_string(),
                    title: skill.title().to_owned(),
                    tools: skill.tools().iter().map(ToString::to_string).collect(),
                    requires_approval: skill.limits().requires_approval,
                })
                .collect(),
            tools: self.agent.tools().to_vec(),
            backends: report,
        }
    }
}
