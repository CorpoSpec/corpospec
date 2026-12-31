//! Product identifier — multi-scheme identification record
//!
//! Each `Product.identifiers[]` slot is filled by N records of typed
//! identifier kinds: GS1 GTIN-8/12/13/14 (retail), ISO/IEC 19770-2 SWID
//! (software identification), NIST CPE (vulnerability matching), CycloneDX
//! / OWASP PURL (SBOM), internal SKU, ISBN (books), MPN (manufacturer
//! part number), ASIN (Amazon), ISRC (music).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// The kinds of identifier we know how to record. Multiple identifiers per
/// product are normal (a SaaS product can carry an SWID tag and a PURL; a
/// physical good can carry a GTIN-13 and a UPC alias).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum IdentifierKind {
    /// GS1 GTIN-8.
    Gtin8,
    /// GS1 GTIN-12 (UPC).
    Gtin12,
    /// GS1 GTIN-13 (EAN).
    Gtin13,
    /// GS1 GTIN-14 (case-level).
    Gtin14,
    /// ISO/IEC 19770-2 Software Identification (SWID) tag.
    SwidTag,
    /// NIST Common Platform Enumeration 2.3 (CPE).
    Cpe,
    /// CycloneDX / OWASP Package URL (PURL).
    Purl,
    /// Internal SKU.
    Sku,
    /// UPC alias of GTIN-12 in North America (retained for explicit
    /// labeling).
    Upc,
    /// EAN alias of GTIN-13 in Europe.
    Ean,
    /// ISBN (books).
    Isbn,
    /// Manufacturer Part Number.
    Mpn,
    /// Amazon Standard Identification Number (de facto, not formal
    /// standard).
    Asin,
    /// International Standard Recording Code (music).
    Isrc,
}

impl IdentifierKind {
    /// Iterate every kind variant in canonical order.
    pub fn all() -> &'static [IdentifierKind] {
        &[
            Self::Gtin8,
            Self::Gtin12,
            Self::Gtin13,
            Self::Gtin14,
            Self::SwidTag,
            Self::Cpe,
            Self::Purl,
            Self::Sku,
            Self::Upc,
            Self::Ean,
            Self::Isbn,
            Self::Mpn,
            Self::Asin,
            Self::Isrc,
        ]
    }

    /// Wire identifier.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gtin8 => "gtin8",
            Self::Gtin12 => "gtin12",
            Self::Gtin13 => "gtin13",
            Self::Gtin14 => "gtin14",
            Self::SwidTag => "swid_tag",
            Self::Cpe => "cpe",
            Self::Purl => "purl",
            Self::Sku => "sku",
            Self::Upc => "upc",
            Self::Ean => "ean",
            Self::Isbn => "isbn",
            Self::Mpn => "mpn",
            Self::Asin => "asin",
            Self::Isrc => "isrc",
        }
    }

    /// Whether this identifier is a GS1 GTIN family member.
    pub fn is_gtin(&self) -> bool {
        matches!(
            self,
            Self::Gtin8 | Self::Gtin12 | Self::Gtin13 | Self::Gtin14 | Self::Upc | Self::Ean
        )
    }

    /// Whether this identifier is software-domain (SWID / CPE / PURL).
    pub fn is_software(&self) -> bool {
        matches!(self, Self::SwidTag | Self::Cpe | Self::Purl)
    }
}

/// Typed product identifier record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ProductIdentifier {
    /// Product this code identifies. Legacy identifiers can omit the link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product"])))]
    pub product: Option<PathRef>,
    pub kind: IdentifierKind,
    /// The identifier value. Validation is per-kind: GTIN values must
    /// match the expected digit length; PURL values must parse per the
    /// CycloneDX PURL spec; etc.
    pub value: String,
    /// Issuing authority (e.g. "GS1", "USPTO", "MyCompany Internal").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_by: Option<String>,
    /// When this identifier became valid for the product.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<IsoDate>,
    /// When this identifier was retired (rare; GTINs are typically
    /// product-lifetime stable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<IsoDate>,
}

impl ProductIdentifier {
    /// Whether this identifier is currently active.
    pub fn is_active(&self) -> bool {
        self.valid_to.is_none()
    }

    /// Whether the identifier kind+value pair *looks* valid by quick
    /// length / prefix check. Real validation lives in
    /// `corpospec-validate` (per-kind regex + checksum). This helper is a
    /// cheap pre-screen for callers.
    pub fn looks_valid(&self) -> bool {
        match self.kind {
            IdentifierKind::Gtin8 => {
                self.value.len() == 8 && self.value.chars().all(|c| c.is_ascii_digit())
            }
            IdentifierKind::Gtin12 | IdentifierKind::Upc => {
                self.value.len() == 12 && self.value.chars().all(|c| c.is_ascii_digit())
            }
            IdentifierKind::Gtin13 | IdentifierKind::Ean => {
                self.value.len() == 13 && self.value.chars().all(|c| c.is_ascii_digit())
            }
            IdentifierKind::Gtin14 => {
                self.value.len() == 14 && self.value.chars().all(|c| c.is_ascii_digit())
            }
            IdentifierKind::Purl => self.value.starts_with("pkg:"),
            IdentifierKind::Cpe => self.value.starts_with("cpe:"),
            IdentifierKind::SwidTag => !self.value.is_empty(),
            IdentifierKind::Sku => !self.value.is_empty(),
            IdentifierKind::Isbn => {
                let len = self.value.replace('-', "").len();
                len == 10 || len == 13
            }
            IdentifierKind::Mpn => !self.value.is_empty(),
            IdentifierKind::Asin => self.value.len() == 10,
            IdentifierKind::Isrc => self.value.len() == 12,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_returns_fourteen_variants() {
        assert_eq!(IdentifierKind::all().len(), 14);
    }

    #[test]
    fn is_gtin_partition() {
        assert!(IdentifierKind::Gtin8.is_gtin());
        assert!(IdentifierKind::Gtin13.is_gtin());
        assert!(IdentifierKind::Ean.is_gtin());
        assert!(!IdentifierKind::Purl.is_gtin());
        assert!(!IdentifierKind::Sku.is_gtin());
    }

    #[test]
    fn is_software_partition() {
        assert!(IdentifierKind::SwidTag.is_software());
        assert!(IdentifierKind::Cpe.is_software());
        assert!(IdentifierKind::Purl.is_software());
        assert!(!IdentifierKind::Gtin13.is_software());
        assert!(!IdentifierKind::Sku.is_software());
    }

    #[test]
    fn looks_valid_for_gtin13() {
        let valid = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Gtin13,
            value: "1234567890123".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(valid.looks_valid());

        let invalid = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Gtin13,
            value: "12345".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(!invalid.looks_valid());
    }

    #[test]
    fn looks_valid_for_purl() {
        let valid = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Purl,
            value: "pkg:generic/demo@1.0.0".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(valid.looks_valid());

        let invalid = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Purl,
            value: "demo".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(!invalid.looks_valid());
    }

    #[test]
    fn looks_valid_for_isbn_10_and_13() {
        let isbn10 = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Isbn,
            value: "0-306-40615-2".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(isbn10.looks_valid());

        let isbn13 = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Isbn,
            value: "978-0-306-40615-7".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(isbn13.looks_valid());

        let invalid = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Isbn,
            value: "X".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(!invalid.looks_valid());
    }

    #[test]
    fn is_active_when_no_valid_to() {
        let id = ProductIdentifier {
            product: None,
            kind: IdentifierKind::Sku,
            value: "INT-001".into(),
            issued_by: None,
            valid_from: None,
            valid_to: None,
        };
        assert!(id.is_active());
    }
}
