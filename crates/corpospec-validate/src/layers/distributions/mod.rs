//! Distribution arithmetic, dated holdings and recorded decisions.
//! Input records remain private. A local payment claim is never a receipt.
mod holdings;

use super::{demand, foundation::Record, stock::visible_label};
use crate::schemas::schema_for_path;
use chrono::NaiveDate;
use corpospec_types::dividend_distribution::{Allocation, Amount, Breakdown};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;

fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| visible_label(s))
        .ok_or("expected a visible distribution field")
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn day(s: &str) -> Result<&str> {
    if s.len() == 10
        && !s.starts_with("0000")
        && s.parse::<NaiveDate>().is_ok_and(|d| d.to_string() == s)
    {
        Ok(s)
    } else {
        Err("use a real distribution date in YYYY-MM-DD format")
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Vote {
    /// One approved item, no competing agenda or contract references.
    /// The schema does not identify a distribution inside an agenda item.
    Recorded,
    AgendaReview,
    SharedResolution,
    NoApprovalClaim,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ownership {
    BeforeRecordDate,
    NoSnapshot,
    RegisterOnly,
    MatchedBasic,
    Conflict,
    Unresolved,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Filing {
    NoneLinked,
    NotFiledByCutoff,
    Reported,
    ReviewScope,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Matches,
    Differs,
    Unavailable,
}

/// Raw local identities are available for building a private event inventory.
/// Report projections use ordinals and omit all source identifiers.
pub struct Recipient<'a> {
    pub party: &'a str,
    pub amounts: Allocation,
    /// Positive basic units in a matching cap table, or zero when absent.
    /// No reliable record-date cap table leaves this field unknown.
    pub basic_units: Option<Amount>,
    pub current_units: Comparison,
    pub paid_on: Option<&'a str>,
    pub undated: bool,
}

pub struct Declaration<'a> {
    pub source: &'a Value,
    pub entity: &'a str,
    pub class: Option<&'a str>,
    pub resolution: &'a Value,
    pub vote: Vote,
    pub ownership: Ownership,
    pub unlisted_holders: Option<usize>,
    pub above_current_limit: Option<bool>,
    pub filing: Filing,
    pub per_unit: Amount,
    pub total: Allocation,
    pub recipients: Vec<Recipient<'a>>,
}

#[derive(PartialEq, Eq)]
enum Purpose {
    Validate,
    Review,
}
struct Index<'a> {
    purpose: Purpose,
    keys: BTreeMap<&'a str, Option<Record<'a>>>,
    entities: usize,
    snapshots: BTreeMap<(&'a str, &'a str), Vec<Record<'a>>>,
    holders: BTreeMap<(&'a str, &'a str), Option<&'a Value>>,
    corrections: BTreeMap<&'a str, Option<&'a Value>>,
    changes: BTreeMap<&'a str, holdings::LateChanges<'a>>,
}

impl<'a> Index<'a> {
    fn new(records: &[Record<'a>], purpose: Purpose) -> Self {
        let mut result = Self {
            purpose,
            keys: demand::index(records),
            entities: records.iter().filter(|r| r.slug == "entity").count(),
            snapshots: BTreeMap::new(),
            holders: BTreeMap::new(),
            corrections: BTreeMap::new(),
            changes: BTreeMap::new(),
        };
        for r in records {
            match r.slug {
                // A recipient alias must observe the same holder dates even
                // in ordinary Layer 4 validation without a dated review.
                "shareholder" => {
                    if let (Ok(owner), Ok(party)) =
                        (result.owner(r.value), result.party(&r.value["party"]))
                    {
                        result
                            .holders
                            .entry((owner, party))
                            .and_modify(|v| *v = None)
                            .or_insert(Some(r.value));
                    }
                }
                "cap-table" | "share-register" if result.purpose == Purpose::Review => {
                    if let (Ok(owner), Some(date)) =
                        (result.owner(r.value), r.value["as_of"].as_str())
                    {
                        result.snapshots.entry((owner, date)).or_default().push(*r);
                    }
                }
                "equity-transaction"
                    if result.purpose == Purpose::Review && r.value["status"] == "posted" =>
                {
                    if let Some(key) = r.value["reversal_of"].as_str()
                        && let Ok(original) = result.canonical(key, &["equity-transaction"])
                    {
                        result
                            .corrections
                            .entry(original)
                            .and_modify(|v| *v = None)
                            .or_insert(Some(r.value));
                    }
                }
                _ => {}
            }
        }
        result
    }

    fn get(&self, key: &str, kinds: &[&str]) -> Result<Record<'a>> {
        let bad = "resolve each distribution reference to one local record of the expected type";
        let record = self
            .keys
            .get(key)
            .copied()
            .flatten()
            .filter(|r| kinds.contains(&r.slug) && !key.contains(':'))
            .ok_or(bad)?;
        let id = field(record.value, "id")?;
        if id.contains(':')
            || !self
                .keys
                .get(id)
                .copied()
                .flatten()
                .is_some_and(|r| std::ptr::eq(record.value, r.value))
        {
            return Err(bad);
        }
        Ok(record)
    }

    fn canonical(&self, key: &str, kinds: &[&str]) -> Result<&'a str> {
        field(self.get(key, kinds)?.value, "id")
    }

    fn owner(&self, v: &Value) -> Result<&'a str> {
        self.canonical(field(v, "entity")?, &["entity"])
    }

    fn party(&self, key: &Value) -> Result<&'a str> {
        let id = key.as_str().ok_or("identify the recipient party")?;
        self.canonical(id, &["person", "entity"])
    }

    fn resolution(&self, d: &Value, entity: &str) -> Result<(&'a Value, Vote)> {
        let decision = self
            .get(field(d, "approving_resolution")?, &["resolution"])?
            .value;
        if self.owner(decision)? != entity {
            return Err("select a resolution of the distribution issuer");
        }
        if matches!(field(d, "status")?, "proposed" | "cancelled") {
            return Ok((decision, Vote::NoApprovalClaim));
        }
        let items = rows(&decision["items"]);
        if day(field(decision, "date")?)? > field(d, "declared_on")?
            || rows(&decision["decision_makers"]).is_empty()
            || !items.iter().any(|i| i["outcome"] == "approved")
        {
            return Err("identify a recorded approval with decision makers by declaration");
        }
        let mut makers = BTreeSet::new();
        for key in rows(&decision["decision_makers"]) {
            let person = self.canonical(key.as_str().unwrap_or_default(), &["person"])?;
            if !makers.insert(person) {
                return Err("list each decision maker only once");
            }
        }
        let mut numbers = BTreeSet::new();
        for item in items {
            if field(item, "subject").is_err()
                || !item["number"]
                    .as_u64()
                    .is_some_and(|n| n > 0 && numbers.insert(n))
            {
                return Err(
                    "identify each agenda item with a visible subject and distinct positive number",
                );
            }
        }
        let clear = items.len() == 1
            && items[0]["related_contract"].is_null()
            && rows(&decision["related_contracts"]).is_empty();
        Ok((
            decision,
            if clear {
                Vote::Recorded
            } else {
                Vote::AgendaReview
            },
        ))
    }

    fn filing(&self, d: &Value, entity: &str, cutoff: &str) -> Result<Filing> {
        if d["withholding_filing_ref"].is_null() {
            return Ok(Filing::NoneLinked);
        }
        let key = field(d, "withholding_filing_ref")?;
        let record = self.get(key, &["tax-return", "regulatory-filing"])?;
        let v = record.value;
        if self.owner(v)? != entity {
            return Err("select a withholding filing of the same issuer");
        }
        let Some(filed) = v["filed_on"].as_str() else {
            return Ok(Filing::NotFiledByCutoff);
        };
        if day(filed)? > cutoff || v["status"] == "draft" {
            return Ok(Filing::NotFiledByCutoff);
        }
        // A filing can cover many distributions and several periods. Never
        // infer a tax payment, rate or statutory due date from this link.
        let compatible = if record.slug == "tax-return" {
            let start = day(field(v, "period_start")?)?;
            let end = day(field(v, "period_end")?)?;
            let in_period = |date: &str| start <= date && date <= end;
            matches!(
                field(v, "tax_kind")?,
                "de_kapitalertragsteuer" | "us_form1099"
            ) && v["currency"] == d["currency"]
                && in_period(field(d, "payment_date")?)
                && rows(&d["lines"])
                    .iter()
                    .filter_map(|line| line["paid_on"].as_str())
                    .filter(|date| *date <= cutoff)
                    .all(in_period)
        } else {
            v["kind"] == "tax_return"
                && matches!(
                    field(v, "status")?,
                    "submitted" | "acknowledged" | "approved" | "late"
                )
        };
        Ok(if compatible {
            Filing::Reported
        } else {
            Filing::ReviewScope
        })
    }

    fn check(&self, d: &'a Value, cutoff: &str) -> Result<Declaration<'a>> {
        self.get(field(d, "id")?, &["dividend-distribution"])?;
        let entity = self.owner(d)?;
        let currency = field(d, "currency")?;
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("supply a three-letter uppercase distribution currency");
        }
        let declared = day(field(d, "declared_on")?)?;
        let record = day(field(d, "record_date")?)?;
        let earliest = declared.max(record);
        if day(field(d, "payment_date")?)? < earliest {
            return Err("payment cannot be scheduled before declaration or the record date");
        }
        if !d["source_fiscal_year"]
            .as_i64()
            .is_some_and(|year| (1..=9999).contains(&year))
        {
            return Err("give the distribution a source fiscal year from 1 to 9999");
        }
        let filing = self.filing(d, entity, cutoff)?;
        let amounts = Breakdown::reconcile(d)?;
        let class = if d["share_class"].is_null() {
            None
        } else {
            Some(self.class(&d["share_class"], entity)?)
        };
        let above_current_limit = class.and_then(|id| self.limit(id, amounts.total.units));
        let status = field(d, "status")?;
        let mut recipients = Vec::new();
        let mut parties = BTreeSet::new();
        for (row, line) in rows(&d["lines"]).iter().zip(amounts.lines) {
            let party = self.recipient(row, entity, record)?;
            if !parties.insert(party) {
                return Err("combine lines for the same recipient party, including aliases");
            }
            let paid = row["paid"]
                .as_bool()
                .ok_or("state whether each recipient was paid")?;
            if (paid && matches!(status, "proposed" | "approved" | "cancelled"))
                || (!paid && (status == "paid" || !row["paid_on"].is_null()))
            {
                return Err("paid flags, dates and distribution status must agree");
            }
            let when = row["paid_on"].as_str().map(day).transpose()?;
            if when.is_some_and(|d| d < earliest) {
                return Err("recipient payment precedes declaration or the record date");
            }
            recipients.push(Recipient {
                party,
                amounts: line,
                current_units: Comparison::Unavailable,
                basic_units: None,
                paid_on: when.filter(|d| *d <= cutoff),
                undated: paid && when.is_none(),
            });
        }
        let (resolution, vote) = self.resolution(d, entity)?;
        Ok(Declaration {
            source: d,
            entity,
            class,
            resolution,
            vote,
            ownership: Ownership::NoSnapshot,
            unlisted_holders: None,
            above_current_limit,
            filing,
            per_unit: amounts.per_unit,
            total: amounts.total,
            recipients,
        })
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if !records.iter().any(|r| r.slug == "dividend-distribution") {
        return;
    }
    let index = Index::new(records, Purpose::Validate);
    for r in records.iter().filter(|r| r.slug == "dividend-distribution") {
        if let Err(why) = index.check(r.value, "9999-12-31") {
            errors.push(format!("Layer 4: {} {why}.", r.path));
        }
    }
}

/// Review a complete, validated checkout at the inclusive cutoff. The report
/// uses current attributes only as context and never reconstructs earlier
/// ownership from today's percentages, formation holdings or unused options.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> Result<Vec<Declaration<'a>>> {
    let cutoff = day(as_of)?;
    let mut docs = Vec::new();
    for (path, value) in records {
        if docs.len() >= 50_000 {
            return Err("limit the review to 50,000 registered records");
        }
        docs.push(Record {
            path,
            value,
            slug: schema_for_path(path).ok_or("use registered company records")?,
        });
    }
    let mut index = Index::new(&docs, Purpose::Review);
    index.index_late_changes(&docs, cutoff)?;
    if index.entities == 0 || !docs.iter().any(|r| r.slug == "manifest") {
        return Err("supply a company manifest and legal entity");
    }
    let selected = entity
        .map(|key| field(index.get(key, &["entity"])?.value, "id"))
        .transpose()?;
    let mut declarations = vec![];
    let mut used = BTreeSet::new();
    let mut shared = BTreeSet::new();
    let mut holdings = BTreeMap::new();
    for r in docs.iter().filter(|r| r.slug == "dividend-distribution") {
        if field(r.value, "declared_on")? > cutoff {
            continue;
        }
        if let Some(selected) = selected
            && index.owner(r.value)? != selected
        {
            continue;
        }
        let mut row = index.check(r.value, cutoff)?;
        let record = field(row.source, "record_date")?;
        // Compare once per issuer, class and record date. Validation needs
        // only the explicit links and arithmetic, never these projections.
        holdings
            .entry((row.entity, record, row.class))
            .or_insert_with(|| index.on_record_date(row.entity, record, row.class, cutoff))
            .compare(&mut row);
        for recipient in &mut row.recipients {
            recipient.current_units = index.current(
                row.entity,
                recipient.party,
                row.class,
                recipient.amounts.units,
            );
        }
        let decision = field(row.resolution, "id")?;
        if row.vote != Vote::NoApprovalClaim && !used.insert(decision) {
            shared.insert(decision);
        }
        declarations.push(row);
    }
    for row in &mut declarations {
        if row.vote != Vote::NoApprovalClaim && shared.contains(field(row.resolution, "id")?) {
            row.vote = Vote::SharedResolution;
        }
    }
    Ok(declarations)
}
