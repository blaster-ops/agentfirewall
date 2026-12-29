use axum::{
    extract::{Request, State},
    http::HeaderMap,
    middleware::Next,
    response::Response,
};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::AppError;
use crate::AppState;

pub const API_KEY_HEADER: &str = "x-api-key";
pub const ADMIN_TOKEN_HEADER: &str = "x-admin-token";
pub const TENANT_ID_HEADER: &str = "x-tenant-id";

#[derive(Debug, Clone, FromRow)]
pub struct AuthenticatedAgent {
    pub agent_id: Uuid,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub agent_name: String,
    pub rate_limit_rpm: i32,
}

/// Computes the lowercase hex SHA-256 digest of a raw API key.
pub fn hash_api_key(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time byte slice comparison to prevent timing side channels.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff: u8 = (a.len() ^ b.len()) as u8;
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0 && a.len() == b.len()
}

/// Axum middleware that authenticates Data Plane requests using `X-API-Key`
/// and binds the verified `AuthenticatedAgent` (including `tenant_id`) to request extensions.
pub async fn require_api_key(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let raw_key = req
        .headers()
        .get(API_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(AppError::Unauthorized("Missing or empty X-API-Key header"))?;

    let key_hash = hash_api_key(raw_key);

    let agent = sqlx::query_as::<_, AuthenticatedAgent>(
        r#"
        SELECT
            k.id AS agent_id,
            k.tenant_id,
            t.name AS tenant_name,
            k.agent_name,
            k.rate_limit_rpm
        FROM api_keys k
        INNER JOIN tenants t ON t.id = k.tenant_id
        WHERE k.key_hash = $1 AND k.is_active = TRUE
        "#,
    )
    .bind(&key_hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(AppError::db)?
    .ok_or(AppError::Unauthorized("Invalid or inactive API key"))?;

    // Strict tenant isolation: reject mismatched explicit tenant headers.
    if let Some(tenant_header) = req.headers().get(TENANT_ID_HEADER) {
        let claimed_str = tenant_header
            .to_str()
            .map_err(|_| AppError::BadRequest("Invalid X-Tenant-Id header encoding".to_string()))?
            .trim();
        let claimed_id = Uuid::parse_str(claimed_str)
            .map_err(|_| AppError::BadRequest("X-Tenant-Id must be a valid UUID".to_string()))?;
        if claimed_id != agent.tenant_id {
            tracing::warn!(
                agent_id = %agent.agent_id,
                authenticated_tenant = %agent.tenant_id,
                "Blocked cross-tenant header mismatch"
            );
            return Err(AppError::Forbidden(
                "X-Tenant-Id does not match the authenticated API key tenant".to_string(),
            ));
        }
    }

    req.extensions_mut().insert(agent);
    Ok(next.run(req).await)
}

/// Validates the Control Plane `X-Admin-Token` header using constant-time comparison.
pub fn verify_admin(headers: &HeaderMap, state: &AppState) -> Result<(), AppError> {
    let provided = headers
        .get(ADMIN_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(AppError::Unauthorized(
            "Missing or empty X-Admin-Token header",
        ))?;

    if !constant_time_eq(
        provided.as_bytes(),
        state.config.admin_api_token.as_bytes(),
    ) {
        return Err(AppError::Unauthorized("Invalid admin token"));
    }

    Ok(())
}

/// Parses the required `X-Tenant-Id` header for tenant-scoped Control Plane endpoints.
pub fn extract_tenant_id(headers: &HeaderMap) -> Result<Uuid, AppError> {
    let raw = headers
        .get(TENANT_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("Missing X-Tenant-Id header".to_string()))?;

    Uuid::parse_str(raw)
        .map_err(|_| AppError::BadRequest("X-Tenant-Id must be a valid UUID".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_demo_key_deterministically() {
        assert_eq!(
            hash_api_key("afw_demo_local_dev_key_2026"),
            "cc545ad76419c3c90d3fb12b9410d20674672b0803aac62990d7e69d86e4c940"
        );
    }

    #[test]
    fn constant_time_compare_works() {
        assert!(constant_time_eq(b"secret_token", b"secret_token"));
        assert!(!constant_time_eq(b"secret_token", b"secret_tokeN"));
        assert!(!constant_time_eq(b"short", b"longer_secret"));
    }
}
