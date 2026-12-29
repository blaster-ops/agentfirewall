use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{extract_tenant_id, verify_admin},
    error::AppError,
    models::{
        AgentKeyView, ApprovalDecisionRequest, ApprovalRequest, ApprovalRequestView,
        ApprovalStatus, AuditLogView, CreatePolicyRequest, Policy, Tenant, UpdatePolicyRequest,
    },
    AppState,
};

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub decision: Option<String>,
    pub tool: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalQuery {
    pub status: Option<String>,
}

pub async fn list_tenants(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;

    let tenants = sqlx::query_as::<_, Tenant>(
        r#"
        SELECT id, name, plan, created_at
        FROM tenants
        ORDER BY created_at ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok(Json(tenants))
}

pub async fn list_agents(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let agents = sqlx::query_as::<_, AgentKeyView>(
        r#"
        SELECT id, tenant_id, agent_name, key_prefix, rate_limit_rpm, is_active, created_at
        FROM api_keys
        WHERE tenant_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok(Json(agents))
}

pub async fn list_policies(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let policies = sqlx::query_as::<_, Policy>(
        r#"
        SELECT id, tenant_id, name, tool_pattern, action, conditions_json,
               priority, is_active, created_at, updated_at
        FROM policies
        WHERE tenant_id = $1
        ORDER BY priority ASC, created_at ASC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok(Json(policies))
}

pub async fn create_policy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePolicyRequest>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let tool_pattern = req.tool_pattern.trim();
    if tool_pattern.is_empty() {
        return Err(AppError::BadRequest(
            "tool_pattern must not be empty".to_string(),
        ));
    }

    let policy = sqlx::query_as::<_, Policy>(
        r#"
        INSERT INTO policies (tenant_id, name, tool_pattern, action, conditions_json, priority, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, tenant_id, name, tool_pattern, action, conditions_json,
                  priority, is_active, created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(req.name.trim())
    .bind(tool_pattern)
    .bind(req.action)
    .bind(&req.conditions_json)
    .bind(req.priority)
    .bind(req.is_active)
    .fetch_one(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok((StatusCode::CREATED, Json(policy)))
}

pub async fn update_policy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePolicyRequest>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    if let Some(ref pattern) = req.tool_pattern {
        if pattern.trim().is_empty() {
            return Err(AppError::BadRequest(
                "tool_pattern must not be empty".to_string(),
            ));
        }
    }

    let policy = sqlx::query_as::<_, Policy>(
        r#"
        UPDATE policies
        SET
            name = COALESCE($3, name),
            tool_pattern = COALESCE($4, tool_pattern),
            action = COALESCE($5, action),
            conditions_json = COALESCE($6, conditions_json),
            priority = COALESCE($7, priority),
            is_active = COALESCE($8, is_active),
            updated_at = NOW()
        WHERE id = $1 AND tenant_id = $2
        RETURNING id, tenant_id, name, tool_pattern, action, conditions_json,
                  priority, is_active, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(req.name.as_deref().map(str::trim))
    .bind(req.tool_pattern.as_deref().map(str::trim))
    .bind(req.action)
    .bind(req.conditions_json)
    .bind(req.priority)
    .bind(req.is_active)
    .fetch_optional(&state.pool)
    .await
    .map_err(AppError::db)?
    .ok_or(AppError::NotFound("Policy not found for tenant"))?;

    Ok(Json(policy))
}

pub async fn delete_policy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let deleted = sqlx::query("DELETE FROM policies WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(tenant_id)
        .execute(&state.pool)
        .await
        .map_err(AppError::db)?;

    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound("Policy not found for tenant"));
    }

    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))))
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuditQuery>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let decision_filter = query
        .decision
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        .map(str::to_ascii_uppercase);

    let tool_pattern = query
        .tool
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let logs = sqlx::query_as::<_, AuditLogView>(
        r#"
        SELECT
            a.id,
            a.tenant_id,
            a.agent_id,
            k.agent_name,
            a.tool_name,
            a.decision,
            a.reason,
            a.latency_ms,
            a.created_at
        FROM audit_logs a
        INNER JOIN api_keys k ON k.id = a.agent_id
        WHERE a.tenant_id = $1
          AND ($2::text IS NULL OR a.decision = $2)
          AND ($3::text IS NULL OR a.tool_name ILIKE $3)
        ORDER BY a.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(tenant_id)
    .bind(decision_filter)
    .bind(tool_pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok(Json(logs))
}

pub async fn list_approvals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ApprovalQuery>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let status_filter = match query.status.as_deref().map(|s| s.trim().to_ascii_uppercase()) {
        None => None,
        Some(s) if s.is_empty() || s == "ALL" => None,
        Some(s) if s == "PENDING" => Some(ApprovalStatus::Pending),
        Some(s) if s == "APPROVED" => Some(ApprovalStatus::Approved),
        Some(s) if s == "REJECTED" => Some(ApprovalStatus::Rejected),
        Some(_) => {
            return Err(AppError::BadRequest(
                "status filter must be PENDING, APPROVED, REJECTED, or ALL".to_string(),
            ));
        }
    };

    let approvals = sqlx::query_as::<_, ApprovalRequestView>(
        r#"
        SELECT
            r.id,
            r.tenant_id,
            r.agent_id,
            k.agent_name,
            r.tool_name,
            r.payload_json,
            r.reason,
            r.status,
            r.decided_by,
            r.decided_at,
            r.expires_at,
            r.created_at
        FROM approval_requests r
        INNER JOIN api_keys k ON k.id = r.agent_id
        WHERE r.tenant_id = $1
          AND ($2::approval_status IS NULL OR r.status = $2)
        ORDER BY r.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(tenant_id)
    .bind(status_filter)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    Ok(Json(approvals))
}

async fn decide_approval(
    state: AppState,
    headers: HeaderMap,
    id: Uuid,
    target_status: ApprovalStatus,
    body: Option<ApprovalDecisionRequest>,
) -> Result<impl IntoResponse, AppError> {
    verify_admin(&headers, &state)?;
    let tenant_id = extract_tenant_id(&headers)?;

    let decided_by = body
        .and_then(|b| b.decided_by)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "admin-console".to_string());

    let updated = sqlx::query_as::<_, ApprovalRequest>(
        r#"
        UPDATE approval_requests
        SET status = $3, decided_by = $4, decided_at = NOW()
        WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING'::approval_status
        RETURNING id, tenant_id, agent_id, tool_name, payload_json, reason,
                  status, decided_by, decided_at, expires_at, created_at
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(target_status)
    .bind(&decided_by)
    .fetch_optional(&state.pool)
    .await
    .map_err(AppError::db)?
    .ok_or(AppError::NotFound(
        "Pending approval request not found for tenant",
    ))?;

    Ok(Json(updated))
}

pub async fn approve_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Option<Json<ApprovalDecisionRequest>>,
) -> Result<impl IntoResponse, AppError> {
    decide_approval(
        state,
        headers,
        id,
        ApprovalStatus::Approved,
        body.map(|b| b.0),
    )
    .await
}

pub async fn reject_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Option<Json<ApprovalDecisionRequest>>,
) -> Result<impl IntoResponse, AppError> {
    decide_approval(
        state,
        headers,
        id,
        ApprovalStatus::Rejected,
        body.map(|b| b.0),
    )
    .await
}
