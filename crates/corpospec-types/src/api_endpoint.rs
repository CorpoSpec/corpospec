//! API endpoint inventory
//!
//! Authoritative list of external + internal API surfaces. Each
//! endpoint maps to an OpenAPI operation (3.1+). Tracks lifecycle
//! (alpha / beta / stable / deprecated / removed), auth requirement,
//! rate limit, PII surface, SLA target, deprecation timeline. Maps
//! to ISO 27001:2022 A.5.21 (managing information security in ICT
//! supply chain), A.8.27 (secure system architecture), and SOC 2
//! CC8.1 (change management). External API deprecation conforms to
//! the **Sunset HTTP header** (RFC 8594).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

/// API kind / protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ApiKind {
    /// REST / HTTP+JSON.
    Rest,
    /// GraphQL.
    Graphql,
    /// gRPC.
    Grpc,
    /// Server-Sent Events.
    Sse,
    /// WebSocket.
    WebSocket,
    /// Webhook (callback we deliver).
    Webhook,
    /// MCP (Model Context Protocol).
    Mcp,
}

/// Audience scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ApiAudience {
    /// Public — anyone with API key / customer credential.
    Public,
    /// Partner — restricted to integration partners.
    Partner,
    /// Internal — within the org / between services.
    Internal,
    /// First-party (Cockpit consumed only).
    FirstParty,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ApiStatus {
    /// Internal-only preview.
    Alpha,
    /// Public preview (no backwards-compat guarantee).
    Beta,
    /// GA / stable.
    Stable,
    /// Deprecated but still functional.
    Deprecated,
    /// Sunset — returns errors.
    Sunset,
    /// Removed from the surface.
    Removed,
}

/// Authentication requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    /// No authentication.
    None,
    /// API key.
    ApiKey,
    /// OAuth 2.0 Bearer token.
    OAuth2Bearer,
    /// Cookie-based session.
    Cookie,
    /// Mutual TLS.
    Mtls,
    /// JWT bearer.
    Jwt,
    /// WebAuthn / passkey.
    Webauthn,
    /// Signed request (HMAC).
    SignedHmac,
}

/// API-endpoint record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ApiEndpoint {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// PathRef to the parent service.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["service-catalog-entry"])))]
    pub service: PathRef,
    pub kind: ApiKind,
    pub method: HttpMethod,
    /// URL path or operation key.
    pub path: String,
    /// OpenAPI operation_id.
    pub operation_id: String,
    /// API version (e.g. "v1", "2026-05-01").
    pub api_version: String,
    pub audience: ApiAudience,
    pub status: ApiStatus,
    pub auth_required: AuthKind,
    /// Scopes / permissions required.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_scopes: Vec<String>,
    /// Rate limit (requests per minute; None = unlimited / inherited).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_rpm: Option<i32>,
    /// PII class of data crossed.
    pub pii_class: PiiClass,
    /// SLO p99 latency target ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p99_latency_target_ms: Option<f64>,
    /// PathRef to OpenAPI / GraphQL schema fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub schema_ref: Option<PathRef>,
    /// PathRef to docs / OpenAPI page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub docs_ref: Option<PathRef>,
    /// First-deprecated date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated_on: Option<IsoDate>,
    /// Date at which Sunset header begins (RFC 8594).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sunset_on: Option<IsoDate>,
    /// PathRef to replacement endpoint (when deprecated).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["api-endpoint"])))]
    pub replaced_by: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
}

impl ApiEndpoint {
    /// Whether the endpoint is currently callable (i.e. not removed).
    pub fn is_callable(&self) -> bool {
        !matches!(self.status, ApiStatus::Removed | ApiStatus::Sunset)
    }

    /// Whether the endpoint has a sunset date set (RFC 8594 header).
    pub fn has_sunset_signal(&self) -> bool {
        self.sunset_on.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_endpoint() -> ApiEndpoint {
        ApiEndpoint {
            id: PathRef("product/api/portal/list-items".into()),
            service: PathRef("product/demo-service".into()),
            kind: ApiKind::Rest,
            method: HttpMethod::Get,
            path: "/v1/items".into(),
            operation_id: "listItems".into(),
            api_version: "v1".into(),
            audience: ApiAudience::FirstParty,
            status: ApiStatus::Stable,
            auth_required: AuthKind::OAuth2Bearer,
            required_scopes: vec!["items:read".into()],
            rate_limit_rpm: Some(120),
            pii_class: PiiClass::Internal,
            p99_latency_target_ms: Some(250.0),
            schema_ref: Some(PathRef("product/demo-service/openapi.yaml".into())),
            docs_ref: Some(PathRef("public/docs/api/v1/items".into())),
            deprecated_on: None,
            sunset_on: None,
            replaced_by: None,
            owner: PathRef("people/team/api".into()),
        }
    }

    #[test]
    fn method_serializes_uppercase() {
        assert_eq!(serde_json::to_string(&HttpMethod::Get).unwrap(), "\"GET\"");
        assert_eq!(
            serde_json::to_string(&HttpMethod::Patch).unwrap(),
            "\"PATCH\""
        );
    }

    #[test]
    fn is_callable_true_for_stable() {
        let e = sample_endpoint();
        assert!(e.is_callable());
    }

    #[test]
    fn is_callable_false_when_sunset() {
        let mut e = sample_endpoint();
        e.status = ApiStatus::Sunset;
        assert!(!e.is_callable());
    }
}
