use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use std::time::Instant;
use uuid::Uuid;

use crate::{
    auth::AuthenticatedAgent,
    error::AppError,
    models::{
        ApprovalRequest, ApprovalStatus, Policy, PolicyAction, ToolCallRequest, ToolCallResponse,
    },
    policy_engine, AppState,
};

async fn insert_audit_log(
    state: &AppState,
    tenant_id: Uuid,
    agent_id: Uuid,
    tool_name: &str,
    decision: &str,
    reason: &str,
    latency_ms: i32,
) -> Result<Uuid, AppError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO audit_logs (tenant_id, agent_id, tool_name, decision, reason, latency_ms)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(agent_id)
    .bind(tool_name)
    .bind(decision)
    .bind(reason)
    .bind(latency_ms.max(0))
    .fetch_one(&state.pool)
    .await
    .map_err(AppError::db)
}

async fn forward_or_simulate(
    state: &AppState,
    tool_name: &str,
    arguments: &Value,
    tenant_id: Uuid,
    agent_name: &str,
) -> Value {
    if let Some(upstream_url) = state.config.upstream_mcp_url.as_deref() {
        let payload = json!({
            "tool_name": tool_name,
            "arguments": arguments,
            "tenant_id": tenant_id,
            "agent_name": agent_name,
        });

        // Deliberately do NOT forward caller X-API-Key to upstream tool servers.
        match state.http_client.post(upstream_url).json(&payload).send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let body = resp.json::<Value>().await.unwrap_or_else(|_| json!({}));
                return json!({
                    "mode": "forwarded",
                    "upstream_status": status,
                    "data": body
                });
            }
            Err(err) => {
                tracing::warn!(error = %err, "Upstream MCP forwarding failed");
                return json!({
                    "mode": "forward_error",
                    "message": "Upstream MCP server could not be reached"
                });
            }
        }
    }

    json!({
        "mode": "simulated",
        "tool_name": tool_name,
        "status": "executed_dry_run",
        "message": "Call permitted by AgentFirewall policy engine (set UPSTREAM_MCP_URL to forward to a real MCP server)"
    })
}

pub async fn handle_tool_call(
    State(state): State<AppState>,
    Extension(agent): Extension<AuthenticatedAgent>,
    Json(req): Json<ToolCallRequest>,
) -> Result<impl IntoResponse, AppError> {
    let started = Instant::now();
    let tool_name = req.tool_name.trim().to_string();
    if tool_name.is_empty() {
        return Err(AppError::BadRequest("tool_name must not be empty".to_string()));
    }

    // 1. Per-agent RPM rate limiting.
    if let Err(retry_after_secs) = state
        .rate_limiter
        .check_and_record(agent.agent_id, agent.rate_limit_rpm)
    {
        let latency_ms = started.elapsed().as_millis() as i32;
        let reason = format!(
            "Rate limit exceeded ({} req/min); retry after {}s",
            agent.rate_limit_rpm, retry_after_secs
        );
        let _ = insert_audit_log(
            &state,
            agent.tenant_id,
            agent.agent_id,
            &tool_name,
            "RATE_LIMITED",
            &reason,
            latency_ms,
        )
        .await;
        return Err(AppError::TooManyRequests {
            retry_after_secs,
            message: reason,
        });
    }

    // 2. If retrying with an approval_request_id, enforce ownership + expiry + guardrails.
    if let Some(approval_id) = req.approval_request_id {
        let approval = sqlx::query_as::<_, ApprovalRequest>(
            r#"
            SELECT id, tenant_id, agent_id, tool_name, payload_json, reason,
                   status, decided_by, decided_at, expires_at, created_at
            FROM approval_requests
            WHERE id = $1 AND tenant_id = $2 AND agent_id = $3 AND tool_name = $4
            "#,
        )
        .bind(approval_id)
        .bind(agent.tenant_id)
        .bind(agent.agent_id)
        .bind(&tool_name)
        .fetch_optional(&state.pool)
        .await
        .map_err(AppError::db)?
        .ok_or(AppError::NotFound("Approval request not found for this agent"))?;

        let now = Utc::now();
        if approval.expires_at <= now {
            let latency_ms = started.elapsed().as_millis() as i32;
            let reason = "Approval request has expired".to_string();
            let audit_log_id = insert_audit_log(
                &state,
                agent.tenant_id,
                agent.agent_id,
                &tool_name,
                "DENY",
                &reason,
                latency_ms,
            )
            .await?;
            return Ok((
                StatusCode::FORBIDDEN,
                Json(ToolCallResponse {
                    decision: "DENY".to_string(),
                    reason,
                    audit_log_id,
                    latency_ms,
                    matched_policy_id: None,
                    approval_request_id: Some(approval.id),
                    status: Some("EXPIRED".to_string()),
                    expires_at: Some(approval.expires_at),
                    result: None,
                }),
            ));
        }

        match approval.status {
            ApprovalStatus::Approved => {
                if let Some(danger_reason) = policy_engine::detect_dangerous_payload(&req.arguments)
                {
                    let latency_ms = started.elapsed().as_millis() as i32;
                    let audit_log_id = insert_audit_log(
                        &state,
                        agent.tenant_id,
                        agent.agent_id,
                        &tool_name,
                        "DENY",
                        &danger_reason,
                        latency_ms,
                    )
                    .await?;
                    return Ok((
                        StatusCode::FORBIDDEN,
                        Json(ToolCallResponse {
                            decision: "DENY".to_string(),
                            reason: danger_reason,
                            audit_log_id,
                            latency_ms,
                            matched_policy_id: None,
                            approval_request_id: Some(approval.id),
                            status: Some("BLOCKED_BY_GUARDRAIL".to_string()),
                            expires_at: Some(approval.expires_at),
                            result: None,
                        }),
                    ));
                }

                let result = forward_or_simulate(
                    &state,
                    &tool_name,
                    &req.arguments,
                    agent.tenant_id,
                    &agent.agent_name,
                )
                .await;
                let latency_ms = started.elapsed().as_millis() as i32;
                let reason = format!("Allowed via approved request {}", approval.id);
                let audit_log_id = insert_audit_log(
                    &state,
                    agent.tenant_id,
                    agent.agent_id,
                    &tool_name,
                    "ALLOW",
                    &reason,
                    latency_ms,
                )
                .await?;
                return Ok((
                    StatusCode::OK,
                    Json(ToolCallResponse {
                        decision: "ALLOW".to_string(),
                        reason,
                        audit_log_id,
                        latency_ms,
                        matched_policy_id: None,
                        approval_request_id: Some(approval.id),
                        status: Some("APPROVED".to_string()),
                        expires_at: Some(approval.expires_at),
                        result: Some(result),
                    }),
                ));
            }
            ApprovalStatus::Pending => {
                let latency_ms = started.elapsed().as_millis() as i32;
                let reason = "Approval request is still PENDING human review".to_string();
                let audit_log_id = insert_audit_log(
                    &state,
                    agent.tenant_id,
                    agent.agent_id,
                    &tool_name,
                    "REQUIRE_APPROVAL",
                    &reason,
                    latency_ms,
                )
                .await?;
                return Ok((
                    StatusCode::ACCEPTED,
                    Json(ToolCallResponse {
                        decision: "REQUIRE_APPROVAL".to_string(),
                        reason,
                        audit_log_id,
                        latency_ms,
                        matched_policy_id: None,
                        approval_request_id: Some(approval.id),
                        status: Some("PENDING".to_string()),
                        expires_at: Some(approval.expires_at),
                        result: None,
                    }),
                ));
            }
            ApprovalStatus::Rejected => {
                let latency_ms = started.elapsed().as_millis() as i32;
                let reason = "Approval request was REJECTED by an administrator".to_string();
                let audit_log_id = insert_audit_log(
                    &state,
                    agent.tenant_id,
                    agent.agent_id,
                    &tool_name,
                    "DENY",
                    &reason,
                    latency_ms,
                )
                .await?;
                return Ok((
                    StatusCode::FORBIDDEN,
                    Json(ToolCallResponse {
                        decision: "DENY".to_string(),
                        reason,
                        audit_log_id,
                        latency_ms,
                        matched_policy_id: None,
                        approval_request_id: Some(approval.id),
                        status: Some("REJECTED".to_string()),
                        expires_at: Some(approval.expires_at),
                        result: None,
                    }),
                ));
            }
        }
    }

    // 3. Load active policies scoped strictly to authenticated tenant_id.
    let policies = sqlx::query_as::<_, Policy>(
        r#"
        SELECT id, tenant_id, name, tool_pattern, action, conditions_json,
               priority, is_active, created_at, updated_at
        FROM policies
        WHERE tenant_id = $1 AND is_active = TRUE
        ORDER BY priority ASC, created_at ASC
        "#,
    )
    .bind(agent.tenant_id)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::db)?;

    let evaluation = policy_engine::evaluate(&tool_name, &req.arguments, &policies);

    match evaluation.action {
        PolicyAction::Allow => {
            let result = forward_or_simulate(
                &state,
                &tool_name,
                &req.arguments,
                agent.tenant_id,
                &agent.agent_name,
            )
            .await;
            let latency_ms = started.elapsed().as_millis() as i32;
            let audit_log_id = insert_audit_log(
                &state,
                agent.tenant_id,
                agent.agent_id,
                &tool_name,
                "ALLOW",
                &evaluation.reason,
                latency_ms,
            )
            .await?;

            tracing::info!(
                tenant_id = %agent.tenant_id,
                tenant_name = %agent.tenant_name,
                agent_id = %agent.agent_id,
                tool_name = %tool_name,
                decision = "ALLOW",
                latency_ms,
                "Evaluated tool call"
            );

            Ok((
                StatusCode::OK,
                Json(ToolCallResponse {
                    decision: "ALLOW".to_string(),
                    reason: evaluation.reason,
                    audit_log_id,
                    latency_ms,
                    matched_policy_id: evaluation.matched_policy_id,
                    approval_request_id: None,
                    status: None,
                    expires_at: None,
                    result: Some(result),
                }),
            ))
        }
        PolicyAction::Deny => {
            let latency_ms = started.elapsed().as_millis() as i32;
            let audit_log_id = insert_audit_log(
                &state,
                agent.tenant_id,
                agent.agent_id,
                &tool_name,
                "DENY",
                &evaluation.reason,
                latency_ms,
            )
            .await?;

            tracing::warn!(
                tenant_id = %agent.tenant_id,
                agent_id = %agent.agent_id,
                tool_name = %tool_name,
                decision = "DENY",
                latency_ms,
                "Blocked tool call"
            );

            Ok((
                StatusCode::FORBIDDEN,
                Json(ToolCallResponse {
                    decision: "DENY".to_string(),
                    reason: evaluation.reason,
                    audit_log_id,
                    latency_ms,
                    matched_policy_id: evaluation.matched_policy_id,
                    approval_request_id: None,
                    status: None,
                    expires_at: None,
                    result: None,
                }),
            ))
        }
        PolicyAction::RequireApproval => {
            let expires_at = Utc::now() + Duration::seconds(state.config.approval_ttl_seconds);
            let approval_id = sqlx::query_scalar::<_, Uuid>(
                r#"
                INSERT INTO approval_requests
                    (tenant_id, agent_id, tool_name, payload_json, reason, status, expires_at)
                VALUES ($1, $2, $3, $4, $5, 'PENDING'::approval_status, $6)
                RETURNING id
                "#,
            )
            .bind(agent.tenant_id)
            .bind(agent.agent_id)
            .bind(&tool_name)
            .bind(&req.arguments)
            .bind(&evaluation.reason)
            .bind(expires_at)
            .fetch_one(&state.pool)
            .await
            .map_err(AppError::db)?;

            let latency_ms = started.elapsed().as_millis() as i32;
            let audit_log_id = insert_audit_log(
                &state,
                agent.tenant_id,
                agent.agent_id,
                &tool_name,
                "REQUIRE_APPROVAL",
                &evaluation.reason,
                latency_ms,
            )
            .await?;

            tracing::info!(
                tenant_id = %agent.tenant_id,
                agent_id = %agent.agent_id,
                tool_name = %tool_name,
                approval_request_id = %approval_id,
                decision = "REQUIRE_APPROVAL",
                latency_ms,
                "Queued tool call for human approval"
            );

            Ok((
                StatusCode::ACCEPTED,
                Json(ToolCallResponse {
                    decision: "REQUIRE_APPROVAL".to_string(),
                    reason: evaluation.reason,
                    audit_log_id,
                    latency_ms,
                    matched_policy_id: evaluation.matched_policy_id,
                    approval_request_id: Some(approval_id),
                    status: Some("PENDING".to_string()),
                    expires_at: Some(expires_at),
                    result: None,
                }),
            ))
        }
    }
}

pub async fn get_own_approval_status(
    State(state): State<AppState>,
    Extension(agent): Extension<AuthenticatedAgent>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let approval = sqlx::query_as::<_, ApprovalRequest>(
        r#"
        SELECT id, tenant_id, agent_id, tool_name, payload_json, reason,
               status, decided_by, decided_at, expires_at, created_at
        FROM approval_requests
        WHERE id = $1 AND tenant_id = $2 AND agent_id = $3
        "#,
    )
    .bind(id)
    .bind(agent.tenant_id)
    .bind(agent.agent_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(AppError::db)?
    .ok_or(AppError::NotFound("Approval request not found"))?;

    Ok((StatusCode::OK, Json(approval)))
}
