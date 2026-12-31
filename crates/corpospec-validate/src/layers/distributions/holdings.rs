//! Use current holdings only for comparison. Eligibility is reviewed against
//! basic units in a snapshot taken on the record date itself.
use super::{
    Amount, BTreeMap, BTreeSet, Comparison, Declaration, Index, Ownership, Record, Result, Value,
    day, field, rows, visible_label,
};
use corpospec_types::equity_transaction::EquityTxType;
use serde::Deserialize;

// A backdated transaction can make an otherwise valid cap table stale.
// Track the latest decision for each effective date prefix, so reviewing
// many distributions does not rescan the issuer's entire transaction log.
type Timeline<'a> = Vec<(&'a str, &'a str)>;

#[derive(Default)]
pub(super) struct LateChanges<'a> {
    all: Timeline<'a>,
    cross_class: Timeline<'a>,
    classes: BTreeMap<&'a str, Timeline<'a>>,
}

impl LateChanges<'_> {
    fn latest(&self, record: &str, class: Option<&str>) -> Option<&str> {
        fn through<'a>(dates: &Timeline<'a>, record: &str) -> Option<&'a str> {
            let end = dates.partition_point(|(effective, _)| *effective <= record);
            dates[..end].last().map(|(_, decision)| *decision)
        }
        match class {
            None => through(&self.all, record),
            Some(key) => through(&self.cross_class, record).max(
                self.classes
                    .get(key)
                    .and_then(|dates| through(dates, record)),
            ),
        }
    }
}

impl<'a> Index<'a> {
    pub(super) fn index_late_changes(
        &mut self,
        records: &[Record<'a>],
        cutoff: &str,
    ) -> Result<()> {
        for r in records
            .iter()
            .filter(|r| r.slug == "equity-transaction" && r.value["status"] != "draft")
        {
            let v = r.value;
            let decision = day(field(v, "tx_date")?)?;
            let effective = day(field(v, "effective_date")?)?;
            if decision > cutoff || decision <= effective {
                continue;
            }
            let kind = EquityTxType::deserialize(&v["tx_type"])
                .map_err(|_| "check the equity event type")?;
            if !kind.affects_share_registry() {
                continue;
            }
            let entity = self.owner(v)?;
            let class = match kind {
                EquityTxType::StockReclassification | EquityTxType::StockClassConversion => None,
                _ => self.class(&v["stock_class_ref"], entity).ok(),
            };
            let revisions = self.changes.entry(entity).or_default();
            revisions.all.push((effective, decision));
            let dates = match class {
                Some(key) => revisions.classes.entry(key).or_default(),
                None => &mut revisions.cross_class,
            };
            dates.push((effective, decision));
        }
        for revisions in self.changes.values_mut() {
            for dates in [&mut revisions.all, &mut revisions.cross_class]
                .into_iter()
                .chain(revisions.classes.values_mut())
            {
                dates.sort_unstable();
                let mut latest = "";
                for (_, decision) in dates {
                    latest = latest.max(*decision);
                    *decision = latest;
                }
            }
        }
        Ok(())
    }

    pub(super) fn class(&self, key: &Value, entity: &str) -> Result<&'a str> {
        let key = key.as_str().unwrap_or_default();
        let c = self.get(key, &["stock-class"])?.value;
        let mut assigned = false;
        for owner in [c, &c["custom"]] {
            if !owner["entity"].is_null() {
                if self.owner(owner)? != entity {
                    return Err("select a stock class of the distribution issuer");
                }
                assigned = true;
            }
        }
        if !assigned && self.entities != 1 && self.purpose == super::Purpose::Review {
            return Err("give the distribution class an explicit issuer in multi-entity records");
        }
        field(c, "id")
    }

    pub(super) fn limit(&self, class: &str, total: Amount) -> Option<bool> {
        let record = self.get(class, &["stock-class"]).ok()?.value;
        let reserved = if record["reserved_shares"].is_null() {
            0
        } else {
            record["reserved_shares"].as_u64()?
        };
        let available = record["authorized_shares"]
            .as_u64()?
            .saturating_sub(reserved);
        Some(total > Amount::read(&Value::from(available))?)
    }

    fn holder(&self, v: &'a Value, entity: &str) -> Result<&'a str> {
        if self.owner(v)? != entity {
            return Err("use a shareholder of the distribution issuer");
        }
        self.party(&v["party"])
    }

    // Both a direct reference and a stakeholder on a snapshot can point
    // at a party with a separate shareholder record for this issuer.
    fn dated_party(&self, party: &'a str, entity: &str, record: &str) -> Result<&'a str> {
        let Some(holder) = self.holders.get(&(entity, party)) else {
            return Ok(party);
        };
        let v = holder.ok_or("identify one shareholder record per party and issuer")?;
        self.get(field(v, "id")?, &["shareholder"])?;
        if day(field(v, "onboarded_at")?)? > record
            || v["exited_at"]
                .as_str()
                .map(day)
                .transpose()?
                .is_some_and(|d| d < record)
        {
            return Err("the shareholder dates exclude the distribution record date");
        }
        Ok(party)
    }

    pub(super) fn recipient(&self, line: &Value, entity: &str, record: &str) -> Result<&'a str> {
        let key = field(line, "recipient")?;
        let target = self.get(key, &["shareholder", "person", "entity"])?;
        let party = if target.slug == "shareholder" {
            self.holder(target.value, entity)?
        } else {
            field(target.value, "id")?
        };
        if party == entity {
            return Err("exclude issuer-held treasury units from distribution recipients");
        }
        self.dated_party(party, entity, record)
    }

    pub(super) fn current(
        &self,
        entity: &str,
        party: &str,
        class: Option<&str>,
        claim: Amount,
    ) -> Comparison {
        let Some(Some(v)) = self.holders.get(&(entity, party)) else {
            return Comparison::Unavailable;
        };
        let mut total = Amount::default();
        for row in rows(&v["holdings"]) {
            let Ok(key) = self.class(&row["share_class"], entity) else {
                return Comparison::Unavailable;
            };
            if class.is_none_or(|id| id == key) {
                let Some(sum) = Amount::read(&row["units"]).and_then(|n| total.checked_add(n))
                else {
                    return Comparison::Unavailable;
                };
                total = sum;
            }
        }
        if total == claim {
            Comparison::Matches
        } else {
            Comparison::Differs
        }
    }

    fn snapshot_party(&self, line: &Value, entity: &str, date: &str) -> Result<&'a str> {
        let target = self.get(
            line.as_str().unwrap_or_default(),
            &["shareholder", "stakeholder"],
        )?;
        let v = target.value;
        let party = match (
            target.slug,
            v["person"].is_string(),
            v["organization"].is_string(),
        ) {
            ("shareholder", _, _) => self.holder(v, entity),
            (_, true, false) => self.party(&v["person"]),
            (_, false, true) => self.party(&v["organization"]),
            _ => Err("a display name alone cannot identify a shareholder"),
        }?;
        self.dated_party(party, entity, date)
    }

    // Layer 4 validates reversal pairs. For a historical register the
    // original is still effective until both correction dates are visible.
    fn effective(&self, tx: &Value, record: &str, cutoff: &str) -> Result<bool> {
        if !tx["reversal_of"].is_null() || day(field(tx, "tx_date")?)? > cutoff {
            return Ok(false);
        }
        match (field(tx, "status")?, self.corrections.get(field(tx, "id")?)) {
            ("posted", None) => Ok(true),
            ("reversed", Some(Some(undo))) => Ok(day(field(undo, "effective_date")?)? > record
                || day(field(undo, "tx_date")?)? > cutoff),
            _ => Ok(false),
        }
    }

    // Register entries may represent a remaining balance after transfers.
    // Compare explicit links, never assume that the full original lot remains.
    fn acquisition(
        &self,
        line: &Value,
        entity: &str,
        date: &str,
        cutoff: &str,
        party: &str,
        class: &str,
    ) -> Result<()> {
        let tx = self
            .get(field(line, "acquired_via")?, &["equity-transaction"])?
            .value;
        let acquired = day(field(line, "acquired_date")?)?;
        let position = Amount::read(&line["quantity"]).ok_or("invalid register quantity")?;
        let serials = rows(&line["serial_numbers"]);
        if acquired > date
            || day(field(tx, "effective_date")?)? != acquired
            || self.owner(tx)? != entity
            || !self.effective(tx, date, cutoff)?
            || self.class(&tx["stock_class_ref"], entity)? != class
            || Amount::read(&tx["quantity"]).is_none_or(|n| n < position)
            || (!serials.is_empty()
                && !tx["certificate_no"].is_null()
                && !serials.contains(&tx["certificate_no"]))
        {
            return Err("unresolved register acquisition");
        }
        let holder = match field(tx, "tx_type")? {
            "stock_transfer" => &tx["to_stakeholder"],
            "stock_issuance"
            | "option_exercise"
            | "warrant_exercise"
            | "convertible_conversion"
            | "stock_class_conversion" => &tx["stakeholder_ref"],
            _ => return Err("a register acquisition must convey units"),
        };
        if self.snapshot_party(holder, entity, date)? != party {
            return Err("register acquisition refers to another party");
        }
        Ok(())
    }

    fn positions(
        &self,
        doc: Record<'a>,
        entity: &str,
        date: &str,
        cutoff: &str,
        class: Option<&str>,
    ) -> Result<BTreeMap<(&'a str, &'a str), Amount>> {
        let (list, target, amount) = if doc.slug == "cap-table" {
            if let Some(selected) = class
                && !rows(&doc.value["classes"])
                    .iter()
                    .any(|c| self.class(&c["stock_class"], entity) == Ok(selected))
            {
                return Err("selected class absent from the record-date cap table");
            }
            ("stakeholder_positions", "stakeholder", "shares_basic")
        } else {
            ("entries", "holder", "quantity")
        };
        let mut positions = BTreeMap::new();
        let mut serials = BTreeSet::new();
        for line in rows(&doc.value[list]) {
            let unit = self.class(&line["stock_class"], entity)?;
            if class.is_some_and(|key| key != unit) {
                continue;
            }
            let n = Amount::read(&line[amount]).ok_or("invalid position quantity")?;
            if !n.positive() {
                continue;
            }
            let party = self.snapshot_party(&line[target], entity, date)?;
            if doc.slug == "share-register" {
                for serial in rows(&line["serial_numbers"]) {
                    if !serial
                        .as_str()
                        .is_some_and(|s| visible_label(s) && serials.insert(s))
                    {
                        return Err("use distinct visible register certificate numbers");
                    }
                }
                self.acquisition(line, entity, date, cutoff, party, unit)?;
            }
            if positions.insert((party, unit), n).is_some() {
                return Err("duplicate party and class in the same snapshot");
            }
        }
        Ok(positions)
    }

    pub(super) fn on_record_date(
        &self,
        entity: &str,
        record: &str,
        class: Option<&str>,
        cutoff: &str,
    ) -> Holdings<'a> {
        if record > cutoff {
            return Holdings::unknown(Ownership::BeforeRecordDate);
        }
        let mut cap = false;
        let latest_change = self
            .changes
            .get(entity)
            .and_then(|v| v.latest(record, class));
        let mut stale = false;
        let mut agreed = None;
        for &doc in self.snapshots.get(&(entity, record)).into_iter().flatten() {
            if doc.slug == "cap-table" {
                let Ok(generated) = field(doc.value, "generated_at").and_then(day) else {
                    return Holdings::unknown(Ownership::Unresolved);
                };
                if generated > cutoff {
                    continue;
                }
                if latest_change.is_some_and(|date| generated < date) {
                    stale = true;
                    continue;
                }
                cap = true;
            }
            let Ok(actual) = self.positions(doc, entity, record, cutoff, class) else {
                return Holdings::unknown(Ownership::Unresolved);
            };
            // Compare each issuer, class and party before grouping. Otherwise
            // opposite discrepancies in two classes can cancel each other.
            if agreed.as_ref().is_some_and(|previous| previous != &actual) {
                return Holdings::unknown(Ownership::Conflict);
            }
            agreed = Some(actual);
        }
        if stale && !cap {
            return Holdings::unknown(Ownership::Unresolved);
        }
        let Some(agreed) = agreed else {
            return Holdings::unknown(Ownership::NoSnapshot);
        };
        let mut units = BTreeMap::new();
        for ((party, _), amount) in agreed {
            // Treasury counts in the issuer snapshots above but is excluded
            // from outstanding units. A parent company is a different party.
            if party == entity {
                continue;
            }
            let n = units.entry(party).or_insert(Amount::default());
            let Some(sum) = n.checked_add(amount) else {
                return Holdings::unknown(Ownership::Unresolved);
            };
            *n = sum;
        }
        Holdings {
            basis: if cap {
                Ownership::MatchedBasic
            } else {
                Ownership::RegisterOnly
            },
            units,
        }
    }
}

pub(super) struct Holdings<'a> {
    basis: Ownership,
    units: BTreeMap<&'a str, Amount>,
}
impl Holdings<'_> {
    fn unknown(basis: Ownership) -> Self {
        Self {
            basis,
            units: BTreeMap::new(),
        }
    }
    pub(super) fn compare(&self, row: &mut Declaration<'_>) {
        row.ownership = self.basis;
        if !matches!(
            self.basis,
            Ownership::MatchedBasic | Ownership::RegisterOnly
        ) {
            return;
        }
        let mut unlisted = self.units.len();
        for recipient in &mut row.recipients {
            let n = self.units.get(recipient.party);
            unlisted -= usize::from(n.is_some());
            let units = n.copied().unwrap_or_default();
            if units != recipient.amounts.units {
                row.ownership = Ownership::Conflict;
            }
            if self.basis == Ownership::MatchedBasic {
                recipient.basic_units = Some(units);
            }
        }
        if unlisted != 0 {
            row.ownership = Ownership::Conflict;
        }
        if self.basis == Ownership::MatchedBasic {
            row.unlisted_holders = Some(unlisted);
        }
    }
}
