//! A bill of materials may cover a service or one member of a bundle.
//! Compare only the same registered product and comparable versions.
use super::{Check, Index};
use serde_json::Value;

fn core(version: &Value) -> Option<&str> {
    let original = version.as_str()?;
    let version = original.strip_prefix('v').unwrap_or(original);
    let bare = version.split(['+', '-']).next()?;
    let mut parts = bare.split('.');
    for _ in 0..3 {
        let number = parts.next()?;
        if number.is_empty()
            || !number.bytes().all(|n| n.is_ascii_digit())
            || (number.len() > 1 && number.starts_with('0'))
        {
            return None;
        }
    }
    parts.next().is_none().then_some(bare)
}

pub(super) fn check(release: &Value, index: &Index<'_>) -> Check {
    let Some(sbom) = index.target(release, "sbom_ref", "software-bill-of-materials") else {
        return Ok(());
    };
    if let Some(product) = index.target(release, "product", "product")
        && index
            .target(sbom, "subject", "product")
            .is_some_and(|s| std::ptr::eq(s, product))
        && let (Some(shipped), Some(listed)) =
            (core(&release["version"]), core(&sbom["subject_version"]))
        && shipped != listed
    {
        return Err("sbom_ref lists a different version of the released product");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::issues;
    use serde_json::json;

    #[test]
    fn references_to_the_same_product_need_the_same_release_version() {
        let mut rows = [
            (
                "product",
                "product/api.yaml",
                json!({"id":"products/server"}),
            ),
            ("product", "product/sdk.yaml", json!({"id":"products/sdk"})),
            (
                "service-catalog-entry",
                "services/db.yaml",
                json!({"id":"services/db"}),
            ),
            (
                "release-record",
                "releases/server.yaml",
                json!({
                    "id":"releases/server", "product":"products/server", "version":"1.8.0", "sbom_ref":"sbom/server"
                }),
            ),
            (
                "software-bill-of-materials",
                "sbom/server.yaml",
                json!({
                    "id":"sbom/server-1-8-0","subject":"product/api","subject_version":"1.8.0"
                }),
            ),
        ];
        for version in ["1.8.0", "v1.8.0+build.2", "e839bf4", "legacy-fall"] {
            rows[4].2["subject_version"] = json!(version);
            assert_eq!(issues(&rows), "");
        }
        for previous in ["v1.7.0", "1.7.0+build.1", "1.7.0"] {
            rows[4].2["subject_version"] = json!(previous);
            assert!(issues(&rows).contains("different version"));
        }
        for separate in ["products/sdk", "services/db", "partner:product/api"] {
            rows[4].2["subject"] = json!(separate);
            assert_eq!(issues(&rows), "");
        }
        rows[4].2["subject"] = json!("products/server");
        rows[3].2["sbom_ref"] = json!("partner:sbom/server");
        assert_eq!(issues(&rows), "");
    }
}
