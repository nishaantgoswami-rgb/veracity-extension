use std::env;

#[derive(Debug, Clone)]
pub struct TypeDbConfig {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub password: String,
    pub read_pool_size: usize,
    pub write_pool_size: usize,
    pub connect_timeout_secs: u64,
    pub query_timeout_secs: u64,
}

impl TypeDbConfig {
    pub fn from_env() -> Self {
        Self {
            host: env::var("TYPEDB_HOST").unwrap_or_else(|_| "localhost".to_string()),
            port: env::var("TYPEDB_PORT")
                .unwrap_or_else(|_| "1729".to_string())
                .parse()
                .unwrap_or(1729),
            database: env::var("TYPEDB_DATABASE").unwrap_or_else(|_| "veracity".to_string()),
            username: env::var("TYPEDB_USERNAME").unwrap_or_else(|_| "admin".to_string()),
            password: env::var("TYPEDB_PASSWORD").unwrap_or_else(|_| "password".to_string()),
            read_pool_size: env::var("TYPEDB_READ_POOL_SIZE")
                .unwrap_or_else(|_| "12".to_string())
                .parse()
                .unwrap_or(12),
            write_pool_size: env::var("TYPEDB_WRITE_POOL_SIZE")
                .unwrap_or_else(|_| "4".to_string())
                .parse()
                .unwrap_or(4),
            connect_timeout_secs: env::var("TYPEDB_CONNECT_TIMEOUT_SECS")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .unwrap_or(10),
            query_timeout_secs: env::var("TYPEDB_QUERY_TIMEOUT_SECS")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .unwrap_or(30),
        }
    }

    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

impl Default for TypeDbConfig {
    fn default() -> Self {
        Self::from_env()
    }
}
