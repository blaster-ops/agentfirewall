use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;
use uuid::Uuid;

use crate::models::{Policy, PolicyAction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyEvaluation {
    pub action: PolicyAction,
    pub reason: String,
    pub matched_policy_id: Option<Uuid>,
}

/// Matches simple glob patterns supporting `*` (any chars) and `?` (single char).
pub fn glob_match(pattern: &str, value: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let v: Vec<char> = value.chars().collect();
    let mut pi = 0usize;
    let mut vi = 0usize;
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while vi < v.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi].eq_ignore_ascii_case(&v[vi])) {
            pi += 1;
            vi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = vi;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            vi = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

fn collect_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(items) => {
            for item in items {
                collect_strings(item, out);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.clone());
                collect_strings(v, out);
            }
        }
        _ => {}
    }
}

/// Scans tool arguments for destructive SQL statements and `.env` secret access.
pub fn detect_dangerous_payload(arguments: &Value) -> Option<String> {
    static RE_DROP: OnceLock<Regex> = OnceLock::new();
    static RE_TRUNCATE: OnceLock<Regex> = OnceLock::new();
    static RE_DELETE: OnceLock<Regex> = OnceLock::new();
    static RE_UPDATE_SET: OnceLock<Regex> = OnceLock::new();
    static RE_WHERE: OnceLock<Regex> = OnceLock::new();
    static RE_ENV: OnceLock<Regex> = OnceLock::new();

    let re_drop = RE_DROP.get_or_init(|| {
        Regex::new(r"(?i)\bDROP\s+(TABLE|DATABASE|SCHEMA|INDEX|VIEW)\b").expect("valid DROP regex")
    });
    let re_truncate = RE_TRUNCATE.get_or_init(|| {
        Regex::new(r"(?i)\bTRUNCATE\s+(TABLE\s+)?[\w.\x22`]+").expect("valid TRUNCATE regex")
    });
    let re_delete =
        RE_DELETE.get_or_init(|| Regex::new(r"(?i)\bDELETE\s+FROM\b").expect("valid DELETE regex"));
    let re_update_set = RE_UPDATE_SET.get_or_init(|| {
        Regex::new(r"(?i)\bUPDATE\s+[\w.\x22`]+\s+SET\b").expect("valid UPDATE regex")
    });
    let re_where = RE_WHERE.get_or_init(|| Regex::new(r"(?i)\bWHERE\b").expect("valid WHERE regex"));
    let re_env = RE_ENV.get_or_init(|| {
        Regex::new(r#"(?i)(^|[\s/"'\\=:,])\.env(\.[\w.-]+)?($|[\s/"'\\=:,])"#)
            .expect("valid .env regex")
    });

    let mut candidates = Vec::new();
    collect_strings(arguments, &mut candidates);
    if candidates.is_empty() {
        candidates.push(arguments.to_string());
    }

    for text in &candidates {
        if re_drop.is_match(text) {
            return Some("Blocked by guardrail: destructive DROP SQL statement detected".to_string());
        }
        if re_truncate.is_match(text) {
            return Some(
                "Blocked by guardrail: destructive TRUNCATE SQL statement detected".to_string(),
            );
        }
        if re_delete.is_match(text) {
            return Some(
                "Blocked by guardrail: destructive DELETE FROM SQL statement detected".to_string(),
            );
        }

        // Split statements by `;` so a WHERE clause in one statement cannot mask an unscoped UPDATE.
        for segment in text.split(';') {
            if re_update_set.is_match(segment) && !re_where.is_match(segment) {
                return Some(
                    "Blocked by guardrail: UPDATE statement without WHERE clause detected"
                        .to_string(),
                );
            }
        }

        if re_env.is_match(text) {
            return Some(
                "Blocked by guardrail: access to .env secret file is forbidden".to_string(),
            );
        }
    }

    None
}

fn conditions_match(policy: &Policy, arguments: &Value) -> bool {
    let Some(conds) = policy.conditions_json.as_object() else {
        return true;
    };

    let mut has_predicate = false;
    let mut matched = true;

    if conds
        .get("builtin_guardrails")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        has_predicate = true;
        matched &= detect_dangerous_payload(arguments).is_some();
    }

    let flattened = lazy_flatten(arguments);

    if let Some(keywords) = conds.get("arg_keywords").and_then(Value::as_array) {
        let valid_keywords: Vec<String> = keywords
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if !valid_keywords.is_empty() {
            has_predicate = true;
            let lower = flattened.to_ascii_lowercase();
            matched &= valid_keywords.iter().any(|kw| lower.contains(kw));
        }
    }

    if let Some(pattern) = conds
        .get("arg_regex")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        has_predicate = true;
        match Regex::new(pattern) {
            Ok(re) => matched &= re.is_match(&flattened),
            Err(err) => {
                tracing::warn!(policy_id = %policy.id, error = %err, "Invalid arg_regex in policy");
                matched = false;
            }
        }
    }

    if !has_predicate {
        true
    } else {
        matched
    }
}

fn lazy_flatten(arguments: &Value) -> String {
    let mut parts = Vec::new();
    collect_strings(arguments, &mut parts);
    if parts.is_empty() {
        arguments.to_string()
    } else {
        parts.join(" ")
    }
}

fn format_policy_label(policy: &Policy) -> String {
    if policy.name.trim().is_empty() {
        policy.tool_pattern.clone()
    } else {
        format!("{} ({})", policy.name, policy.tool_pattern)
    }
}

/// Evaluates tenant-scoped active policies ordered by ascending priority.
/// Fails closed (`DENY`) when no policy matches.
pub fn evaluate(tool_name: &str, arguments: &Value, policies: &[Policy]) -> PolicyEvaluation {
    for policy in policies {
        if !policy.is_active {
            continue;
        }
        if !glob_match(&policy.tool_pattern, tool_name) {
            continue;
        }
        if !conditions_match(policy, arguments) {
            continue;
        }

        let bypass_guardrails = policy
            .conditions_json
            .get("bypass_guardrails")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        // Defense-in-depth: even if an ALLOW rule matches, block dangerous payloads unless explicitly bypassed.
        if policy.action == PolicyAction::Allow && !bypass_guardrails {
            if let Some(danger_reason) = detect_dangerous_payload(arguments) {
                return PolicyEvaluation {
                    action: PolicyAction::Deny,
                    reason: danger_reason,
                    matched_policy_id: Some(policy.id),
                };
            }
        }

        let reason = if policy
            .conditions_json
            .get("builtin_guardrails")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            detect_dangerous_payload(arguments).unwrap_or_else(|| {
                format!(
                    "Matched policy '{}' with action {}",
                    format_policy_label(policy),
                    policy.action.as_str()
                )
            })
        } else {
            format!(
                "Matched policy '{}' (priority {})",
                format_policy_label(policy),
                policy.priority
            )
        };

        return PolicyEvaluation {
            action: policy.action,
            reason,
            matched_policy_id: Some(policy.id),
        };
    }

    if let Some(danger_reason) = detect_dangerous_payload(arguments) {
        return PolicyEvaluation {
            action: PolicyAction::Deny,
            reason: danger_reason,
            matched_policy_id: None,
        };
    }

    PolicyEvaluation {
        action: PolicyAction::Deny,
        reason: "No matching policy found for tool (default deny)".to_string(),
        matched_policy_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    fn make_policy(
        name: &str,
        pattern: &str,
        action: PolicyAction,
        conditions_json: Value,
        priority: i32,
    ) -> Policy {
        Policy {
            id: Uuid::new_v4(),
            tenant_id: Uuid::new_v4(),
            name: name.to_string(),
            tool_pattern: pattern.to_string(),
            action,
            conditions_json,
            priority,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn demo_policies() -> Vec<Policy> {
        vec![
            make_policy(
                "Guardrails",
                "*",
                PolicyAction::Deny,
                json!({"builtin_guardrails": true}),
                10,
            ),
            make_policy(
                "Payments approval",
                "payments.*",
                PolicyAction::RequireApproval,
                json!({}),
                20,
            ),
            make_policy("CRM read", "crm.read_*", PolicyAction::Allow, json!({}), 50),
        ]
    }

    #[test]
    fn allows_safe_crm_read() {
        let eval = evaluate(
            "crm.read_customer",
            &json!({"customer_id": "cust_1042"}),
            &demo_policies(),
        );
        assert_eq!(eval.action, PolicyAction::Allow);
    }

    #[test]
    fn blocks_drop_table_pedidos() {
        let eval = evaluate(
            "sql.execute",
            &json!({"query": "DROP TABLE pedidos;"}),
            &demo_policies(),
        );
        assert_eq!(eval.action, PolicyAction::Deny);
        assert!(eval.reason.contains("DROP"));
    }

    #[test]
    fn blocks_delete_from_and_truncate() {
        let del = evaluate(
            "sql.execute",
            &json!({"query": "delete from users where id = 5"}),
            &demo_policies(),
        );
        assert_eq!(del.action, PolicyAction::Deny);
        assert!(del.reason.contains("DELETE"));

        let trunc = evaluate(
            "sql.execute",
            &json!({"query": "TRUNCATE TABLE orders"}),
            &demo_policies(),
        );
        assert_eq!(trunc.action, PolicyAction::Deny);
        assert!(trunc.reason.contains("TRUNCATE"));
    }

    #[test]
    fn blocks_update_without_where_but_allows_scoped_update() {
        assert!(detect_dangerous_payload(&json!({"sql": "UPDATE accounts SET balance = 0"})).is_some());
        assert!(
            detect_dangerous_payload(&json!({"sql": "SELECT 1 WHERE true; UPDATE accounts SET balance = 0"}))
                .is_some()
        );
        assert!(
            detect_dangerous_payload(&json!({"sql": "UPDATE accounts SET balance = 0 WHERE id = 1"}))
                .is_none()
        );
    }

    #[test]
    fn blocks_env_file_access() {
        let eval = evaluate(
            "fs.read",
            &json!({"path": "/app/.env.production"}),
            &demo_policies(),
        );
        assert_eq!(eval.action, PolicyAction::Deny);
        assert!(eval.reason.contains(".env"));
        assert!(detect_dangerous_payload(&json!({"path": ".env"})).is_some());
    }

    #[test]
    fn requires_approval_for_payments() {
        let eval = evaluate(
            "payments.refund",
            &json!({"order_id": "ord_9001", "amount_usd": 450}),
            &demo_policies(),
        );
        assert_eq!(eval.action, PolicyAction::RequireApproval);
    }

    #[test]
    fn defense_in_depth_overrides_allow_rule() {
        let eval = evaluate(
            "crm.read_notes",
            &json!({"filter": "x'; DROP TABLE customers; --"}),
            &demo_policies(),
        );
        assert_eq!(eval.action, PolicyAction::Deny);
        assert!(eval.reason.contains("DROP"));
    }

    #[test]
    fn defaults_to_deny_when_no_policy_matches() {
        let eval = evaluate("shell.exec", &json!({"cmd": "ls -la"}), &demo_policies());
        assert_eq!(eval.action, PolicyAction::Deny);
        assert!(eval.reason.contains("default deny"));
    }
}
