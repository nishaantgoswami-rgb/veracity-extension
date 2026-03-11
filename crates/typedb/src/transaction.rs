use typedb_driver::{
    transaction::Transaction as TDbTransaction,
    answer::Answer,
};

use crate::error::{Result, TypeDbError};
use crate::query::{ScopedQuery, SchemaQuery};
use crate::types::{QueryResult, QueryRow};

pub struct TypeDbTransaction {
    inner: TDbTransaction,
    is_write: bool,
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
        let answers = self
            .inner
            .query(typeql)
            .await
            .map_err(|e| TypeDbError::Query(e.to_string()))?;

        let rows: Vec<QueryRow> = answers
            .map(|a| QueryRow::from(a))
            .collect();

        Ok(QueryResult { rows })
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

    pub async fn commit(mut self) -> Result<()> {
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

    pub async fn rollback(self) -> Result<()> {
        Ok(())
    }
}
