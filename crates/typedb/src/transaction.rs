//! Transaction helpers for TypeDB operations.

use futures::StreamExt;
use typedb_driver::{answer::QueryAnswer, transaction::Transaction as TDbTransaction};

use crate::error::{Result, TypeDbError};
use crate::query::{SchemaQuery, ScopedQuery};
use crate::types::{QueryResult, QueryRow};

/// A wrapper around a TypeDB transaction with ergonomic methods.
pub struct TypeDbTransaction {
    inner: TDbTransaction,
    is_write: bool,
    #[allow(dead_code)]
    is_schema: bool,
}

impl TypeDbTransaction {
    pub(crate) fn new_read(inner: TDbTransaction) -> Self {
        Self {
            inner,
            is_write: false,
            is_schema: false,
        }
    }

    pub(crate) fn new_write(inner: TDbTransaction) -> Self {
        Self {
            inner,
            is_write: true,
            is_schema: false,
        }
    }

    pub(crate) fn new_schema(inner: TDbTransaction) -> Self {
        Self {
            inner,
            is_write: true,
            is_schema: true,
        }
    }

    /// Execute a scoped query and return all results.
    pub async fn execute(&self, query: &ScopedQuery) -> Result<QueryResult> {
        let typeql = query.to_typeql();
        let answer = self
            .inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Query(e.to_string()))?;

        match answer {
            QueryAnswer::ConceptRowStream(_header, mut stream) => {
                let mut rows = Vec::new();
                while let Some(row_result) = stream.next().await {
                    let row = row_result.map_err(|e| TypeDbError::Query(e.to_string()))?;
                    rows.push(QueryRow::from_row(&row));
                }
                Ok(QueryResult { rows })
            }
            QueryAnswer::ConceptDocumentStream(_header, mut stream) => {
                let mut rows = Vec::new();
                while let Some(doc_result) = stream.next().await {
                    let doc = doc_result.map_err(|e| TypeDbError::Query(e.to_string()))?;
                    rows.push(QueryRow::from_document(doc));
                }
                Ok(QueryResult { rows })
            }
            QueryAnswer::Ok(_) => Ok(QueryResult { rows: vec![] }),
        }
    }

    /// Execute a scoped query and return the first result.
    pub async fn execute_one(&self, query: &ScopedQuery) -> Result<Option<QueryRow>> {
        let result = self.execute(query).await?;
        Ok(result.rows.into_iter().next())
    }

    /// Execute a scoped query and check if any results exist.
    pub async fn exists(&self, query: &ScopedQuery) -> Result<bool> {
        let result = self.execute(query).await?;
        Ok(!result.rows.is_empty())
    }

    /// Execute a schema query. Only allowed on schema transactions.
    pub async fn execute_schema(&self, query: &SchemaQuery) -> Result<()> {
        if !self.is_schema {
            return Err(TypeDbError::Transaction(
                "execute_schema requires a schema transaction".into(),
            ));
        }
        let typeql = query.to_typeql();
        self.inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Schema(e.to_string()))?;
        Ok(())
    }

    /// Commit a write transaction.
    pub async fn commit(self) -> Result<()> {
        if !self.is_write {
            return Err(TypeDbError::Transaction(
                "Cannot commit a read transaction".to_string(),
            ));
        }
        self.inner
            .commit()
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))
    }

    /// Rollback (close without commit).
    pub async fn rollback(self) -> Result<()> {
        self.inner
            .rollback()
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))
    }

    /// Execute a raw TypeQL query string and return the raw QueryAnswer.
    /// This is useful for low-level operations that don't fit the query builder patterns.
    pub async fn query_raw(&self, typeql: &str) -> Result<typedb_driver::answer::QueryAnswer> {
        self.inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Query(e.to_string()))
    }

    /// Execute a raw TypeQL query string on a schema transaction.
    /// Only allowed on schema transactions.
    /// Returns error if the query does not return QueryAnswer::Ok (e.g., for DDL failures).
    pub async fn query_raw_schema(&self, typeql: &str) -> Result<()> {
        if !self.is_schema {
            return Err(TypeDbError::Transaction(
                "query_raw_schema requires a schema transaction".into(),
            ));
        }
        let answer = self
            .inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Schema(e.to_string()))?;

        match answer {
            QueryAnswer::Ok(_) => Ok(()),
            _ => Err(TypeDbError::Query(
                "Expected QueryAnswer::Ok for DDL query, got a different answer type".into(),
            )),
        }
    }
}
