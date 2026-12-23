//! Object storage.
//!
//! RustFS speaks the S3 API, so the client is `object_store`'s S3 backend
//! pointed at the RustFS endpoint. Arrow lives on this side of the wire:
//! [`ObjectBucket::put_batch`] writes a record batch as a Parquet object and
//! [`ObjectBucket::get_batches`] reads one back.

use std::sync::Arc;

use agent_core::PortError;
use agent_core::ports::ObjectPort;
use arrow::record_batch::RecordBatch;
use bytes::Bytes;
use object_store::aws::AmazonS3Builder;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::{ObjectStore, ObjectStoreExt, PutPayload};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const OBJECTS: &str = "objects";

/// How to reach the bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectsConfig {
    /// S3 endpoint of the RustFS server, for example `http://localhost:9000`.
    pub endpoint: String,
    /// Bucket name.
    pub bucket: String,
    /// Access key id.
    pub access_key: String,
    /// Secret access key.
    pub secret_key: String,
    /// Region label; RustFS accepts any, `us-east-1` is conventional.
    pub region: String,
}

/// One bucket.
#[derive(Clone)]
pub struct ObjectBucket {
    store: Arc<dyn ObjectStore>,
    backend: &'static str,
}

impl ObjectBucket {
    /// Open the bucket described by `config`. Plain `http://` endpoints are
    /// allowed so a local RustFS works without TLS.
    pub fn connect(config: &ObjectsConfig) -> Result<Self, PortError> {
        let store = AmazonS3Builder::new()
            .with_endpoint(&config.endpoint)
            .with_bucket_name(&config.bucket)
            .with_access_key_id(&config.access_key)
            .with_secret_access_key(&config.secret_key)
            .with_region(&config.region)
            .with_allow_http(config.endpoint.starts_with("http://"))
            .build()
            .map_err(|error| PortError::backend(OBJECTS, error))?;
        Ok(Self {
            store: Arc::new(store),
            backend: "rustfs",
        })
    }

    /// A bucket kept in the process, for development and tests.
    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            store: Arc::new(InMemory::new()),
            backend: "local",
        }
    }

    /// The backend name reported on status pages.
    #[must_use]
    pub fn backend(&self) -> &'static str {
        self.backend
    }

    /// Write `batch` at `path` as one Parquet object.
    pub async fn put_batch(&self, path: &str, batch: &RecordBatch) -> Result<(), PortError> {
        let mut buffer = Vec::new();
        let mut writer = ArrowWriter::try_new(&mut buffer, batch.schema(), None)
            .map_err(|error| PortError::backend(OBJECTS, error))?;
        writer
            .write(batch)
            .map_err(|error| PortError::backend(OBJECTS, error))?;
        writer
            .close()
            .map_err(|error| PortError::backend(OBJECTS, error))?;
        ObjectPort::put(self, path, buffer).await
    }

    /// Read the Parquet object at `path` back into record batches.
    pub async fn get_batches(&self, path: &str) -> Result<Vec<RecordBatch>, PortError> {
        let bytes = Bytes::from(ObjectPort::get(self, path).await?);
        let reader = ParquetRecordBatchReaderBuilder::try_new(bytes)
            .map_err(|error| PortError::backend(OBJECTS, error))?
            .build()
            .map_err(|error| PortError::backend(OBJECTS, error))?;
        reader
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| PortError::backend(OBJECTS, error))
    }
}

impl ObjectPort for ObjectBucket {
    async fn put(&self, path: &str, bytes: Vec<u8>) -> Result<(), PortError> {
        self.store
            .put(&Path::from(path), PutPayload::from(bytes))
            .await
            .map(|_| ())
            .map_err(|error| PortError::backend(OBJECTS, error))
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, PortError> {
        let result = self
            .store
            .get(&Path::from(path))
            .await
            .map_err(|error| match error {
                object_store::Error::NotFound { .. } => PortError::NotFound(path.to_owned()),
                other => PortError::backend(OBJECTS, other),
            })?;
        result
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|error| PortError::backend(OBJECTS, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Int64Array, StringArray};
    use arrow::datatypes::{DataType, Field, Schema};

    #[tokio::test]
    async fn record_batch_round_trips_as_parquet() -> Result<(), Box<dyn std::error::Error>> {
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("note", DataType::Utf8, false),
        ]));
        let batch = RecordBatch::try_new(
            schema,
            vec![
                Arc::new(Int64Array::from(vec![1, 2, 3])),
                Arc::new(StringArray::from(vec!["a", "b", "c"])),
            ],
        )?;

        let bucket = ObjectBucket::in_memory();
        bucket.put_batch("runs/one.parquet", &batch).await?;
        let read = bucket.get_batches("runs/one.parquet").await?;

        assert_eq!(read.len(), 1);
        assert_eq!(read.first(), Some(&batch));
        Ok(())
    }

    #[tokio::test]
    async fn missing_object_is_not_found() {
        let bucket = ObjectBucket::in_memory();
        assert!(matches!(
            ObjectPort::get(&bucket, "nope").await,
            Err(PortError::NotFound(_))
        ));
    }
}
