use futures::StreamExt;
use typedb_driver::{answer::QueryAnswer, transaction::Transaction as TDbTransaction};

use crate::error::{Result, TypeDbError};
use crate::query::{SchemaQuery, ScopedQuery};
use crate::types::{QueryResult, QueryRow};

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

    pub async fn execute_one(&self, query: &ScopedQuery) -> Result<Option<QueryRow>> {
        let mut result = self.execute(query).await?;
        Ok(result.rows.pop())
    }

    pub async fn exists(&self, query: &ScopedQuery) -> Result<bool> {
        let result = self.execute(query).await?;
        Ok(!result.rows.is_empty())
    }

    pub async fn execute_schema(&self, query: &SchemaQuery) -> Result<()> {
        let typeql = query.to_typeql();
        self.inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Schema(e.to_string()))?;
        Ok(())
    }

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

    pub async fn rollback(&self) -> Result<()> {
        self.inner
            .rollback()
            .await
            .map_err(|e| TypeDbError::Transaction(e.to_string()))
    }
}
