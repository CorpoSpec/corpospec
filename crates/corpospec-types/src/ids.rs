//! Typed identifiers distinguish company, integration and tenant IDs. Use PathRef for document references.

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Declare a typed ID newtype. Derives serde + (optionally) schemars + ts-rs,
/// and implements `Display`, `FromStr`, `AsRef<str>`, and the minimal
/// construction surface (`new`, `as_str`, `into_inner`).
macro_rules! typed_id {
    (
        $(#[$meta:meta])*
        $name:ident
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[cfg_attr(feature = "ts", ts(export))]
        pub struct $name(String);

        impl $name {
            /// Construct from trusted internal input (committed manifests,
            /// derived values, tests). Boundary code should use `FromStr`
            /// so that future validation hooks in one place.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Borrow the inner string.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Consume the newtype and return the inner string.
            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl FromStr for $name {
            type Err = Infallible;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Ok(Self(s.to_string()))
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl From<&$name> for String {
            fn from(value: &$name) -> Self {
                value.0.clone()
            }
        }
    };
}

typed_id! {
    /// Tenant slug for a company (e.g. `"harbor-roast"`, `"acme-corp"`). Kebab-case
    /// directory identifier used to route MCP tool calls, Git repos, and
    /// voice-agent sessions to the correct tenant workspace.
    CompanyId
}

typed_id! {
    /// UUID for a tenant in the Supabase multi-tenant schema. Distinct from
    /// `CompanyId` — `TenantId` identifies an external account owner,
    /// `CompanyId` identifies the company workspace they own.
    TenantId
}

typed_id! {
    /// Integration slug (e.g. `"payments-prod"`, `"ads-main"`). Per-company;
    /// used by the secret store and connector registry to scope credentials
    /// and dispatch connectors.
    IntegrationId
}

typed_id! {
    /// Business Decision Record identifier. Canonically the four-digit prefix
    /// of a BDR file (e.g. `"0001"`) or the full slug
    /// (e.g. `"0001-entity-formation"`). Use `PathRef` for the full path
    /// `governance/decisions/0001-entity-formation` and `BdrId` for the
    /// short form that crosses MCP and workflow boundaries.
    BdrId
}

typed_id! {
    /// Financial record identifier (e.g. a projection slug or invoice id).
    /// Boundary newtype only — internal storage remains `PathRef` where a
    /// cross-entity pointer is needed.
    FinancialId
}

typed_id! {
    /// Brand pillar identifier. Slug form (e.g. `"foundation"`, `"voice"`,
    /// `"colors"`). Not a `PathRef` — pillars are a fixed enumeration, but
    /// the MCP surface passes the name as an opaque string; this gates that
    /// boundary.
    BrandPillarId
}

typed_id! {
    /// Stakeholder identifier (investor slug, board-member slug). Crosses the
    /// MCP boundary in the governance tool surface.
    StakeholderId
}

typed_id! {
    /// Person slug. Distinct from `PathRef` (`people/team/member`) — `PersonId`
    /// is the short identifier carried on wire payloads where the full
    /// PathRef is not needed.
    PersonId
}

typed_id! {
    /// Metric definition identifier. Typically a slug like `"mrr"` or the
    /// full PathRef form `metrics/definitions/mrr` — both are accepted; the
    /// boundary validator decides which. Using the newtype makes it visible
    /// which MCP tools accept which shape.
    MetricId
}

typed_id! {
    /// Opaque identifier of a workflow execution.
    RunId
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn company_id_display_roundtrip() {
        let c: CompanyId = "demo".parse().unwrap();
        assert_eq!(c.to_string(), "demo");
        assert_eq!(c.as_str(), "demo");
    }

    #[test]
    fn company_id_serde_roundtrip() {
        let c = CompanyId::new("sample");
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(json, "\"sample\"");
        let back: CompanyId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn company_id_hashable() {
        let mut map: HashMap<CompanyId, i32> = HashMap::new();
        map.insert(CompanyId::new("demo"), 1);
        map.insert(CompanyId::new("sample"), 2);
        assert_eq!(map.get(&CompanyId::new("demo")).copied(), Some(1));
    }

    #[test]
    fn financial_id_into_inner_consumes() {
        let f = FinancialId::new("projection-2026-q2");
        let raw = f.into_inner();
        assert_eq!(raw, "projection-2026-q2");
    }

    #[test]
    fn brand_pillar_id_as_ref_str() {
        let p = BrandPillarId::new("voice");
        fn takes_str(s: &str) -> usize {
            s.len()
        }
        assert_eq!(takes_str(p.as_ref()), 5);
    }

    #[test]
    fn stakeholder_id_ordering() {
        let mut ids = [
            StakeholderId::new("zed"),
            StakeholderId::new("alpha"),
            StakeholderId::new("mid"),
        ];
        ids.sort();
        assert_eq!(ids[0].as_str(), "alpha");
        assert_eq!(ids[2].as_str(), "zed");
    }

    #[test]
    fn metric_id_from_string_ref() {
        let s = "mrr";
        let m: MetricId = s.parse().unwrap();
        let back: String = (&m).into();
        assert_eq!(back, "mrr");
    }
}
