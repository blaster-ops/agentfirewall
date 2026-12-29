use std::env;
use std::fmt;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub admin_api_token: String,
    pub seed_demo_data: bool,
    pub seed_sql_path: String,
    pub approval_ttl_seconds: i64,
    pub upstream_mcp_url: Option<String>,
}

// Custom Debug implementation to guarantee credentials never reach logs.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[REDACTED]")
            .field("port", &self.port)
            .field("admin_api_token", &"[REDACTED]")
            .field("seed_demo_data", &self.seed_demo_data)
            .field("seed_sql_path", &self.seed_sql_path)
            .field("approval_ttl_seconds", &self.approval_ttl_seconds)
            .field(
                "upstream_mcp_url",
                &self.upstream_mcp_url.as_deref().map(|_| "[CONFIGURED]"),
            )
            .finish()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL environment variable is required".to_string())?;
        if database_url.trim().is_empty() {
            return Err("DATABASE_URL must not be empty".to_string());
        }

        let admin_api_token = env::var("ADMIN_API_TOKEN")
            .map_err(|_| "ADMIN_API_TOKEN environment variable is required".to_string())?;
        if admin_api_token.trim().is_empty() {
            return Err("ADMIN_API_TOKEN must not be empty".to_string());
        }

        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid PORT value: {e}"))?;

        let seed_demo_data = env::var("SEED_DEMO_DATA")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
            .unwrap_or(false);

        let seed_sql_path = env::var("SEED_SQL_PATH")
            .unwrap_or_else(|_| "/app/seed.sql".to_string());

        let approval_ttl_seconds = env::var("APPROVAL_TTL_SECONDS")
            .unwrap_or_else(|_| "900".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid APPROVAL_TTL_SECONDS value: {e}"))?
            .max(30);

        let upstream_mcp_url = env::var("UPSTREAM_MCP_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            database_url,
            port,
            admin_api_token,
            seed_demo_data,
            seed_sql_path,
            approval_ttl_seconds,
            upstream_mcp_url,
        })
    }
}
