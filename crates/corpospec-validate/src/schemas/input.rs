//! Checkout-aware dispatch for paths that used to be company-local.
//! The canonical registry and published schemas always describe new records.
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A missing, malformed or contradictory manifest always uses current rules.
#[derive(Clone, Copy, Default)]
pub struct InputLayout {
    opaque_mcp_servers: bool,
}

impl InputLayout {
    /// Only these published versions described a tool's server as an opaque
    /// artefact. Require both pins rather than accepting a numeric prefix.
    pub fn from_manifest(manifest: &Value) -> Self {
        let opaque_mcp_servers = matches!(
            manifest.get("corpospec_version").and_then(Value::as_str),
            Some("0.16.0" | "0.17.0" | "0.17.1" | "0.18.1" | "0.18.2" | "0.19.0")
        ) && manifest["corpospec_version"] == manifest["schema_version"]
            && jsonschema::draft202012::options()
                .should_validate_formats(true)
                .build(schemars::schema_for!(corpospec_types::manifest::Manifest).as_value())
                .is_ok_and(|schema| schema.is_valid(manifest));
        Self { opaque_mcp_servers }
    }

    /// Legacy tools may point to an opaque artefact when the checkout has
    /// no typed registrations.
    pub fn allows_opaque_servers(self) -> bool {
        self.opaque_mcp_servers
    }

    /// Only the root manifest can select a compatibility rule.
    pub fn for_company(parsed: &[(PathBuf, Value)], root: &Path) -> Self {
        parsed
            .iter()
            .find(|(path, _)| path.strip_prefix(root).unwrap_or(path) == Path::new("manifest.yaml"))
            .map(|(_, doc)| Self::from_manifest(doc))
            .unwrap_or_default()
    }

    /// Keep a local descriptor outside the typed inventory. The explicit old
    /// discriminator is required. Even a null registration-specific field
    /// routes the document back to the strict schema.
    pub fn is_local_server(self, relative: &str, doc: &Value) -> bool {
        self.opaque_mcp_servers
            && relative.ends_with(".yaml")
            && doc.get("kind").and_then(Value::as_str) == Some("mcp_server")
            && super::schema_for_path(relative) == Some("mcp-server")
            && [
                "/entity",
                "/owner",
                "/rate_limits/scopes_rpm",
                "/observability/error_reporting_env",
                "/$schema",
                "/schema_version",
                "/corpospec_version",
            ]
            .iter()
            .all(|field| doc.pointer(field).is_none())
    }

    pub(crate) fn schema(self, relative: &str, doc: &Value) -> Option<&'static str> {
        if self.is_local_server(relative, doc) {
            None
        } else {
            super::schema_for_path(relative)
        }
    }
}
