//! Use current holdings only for comparison. Eligibility is reviewed against
//! basic units in a snapshot taken on the record date itself.
use super::{
    Amount, BTreeMap, Comparison, Declaration, Index, Ownership, Record, Result, Value, day, field,
    rows,
};

impl<'a> Index<'a> {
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

    fn holder(&self, v: &'a Value, entity: &str, record: &str) -> Result<&'a str> {
        if self.owner(v)? != entity {
            return Err("use a shareholder of the distribution issuer");
        }
        if day(field(v, "onboarded_at")?)? > record
            || v["exited_at"]
                .as_str()
                .map(day)
                .transpose()?
                .is_some_and(|d| d < record)
        {
            return Err("the shareholder dates exclude the distribution record date");
        }
        self.party(&v["party"])
    }

    pub(super) fn recipient(&self, line: &Value, entity: &str, record: &str) -> Result<&'a str> {
        let key = field(line, "recipient")?;
        let target = self.get(key, &["shareholder", "person", "entity"])?;
        if target.slug == "shareholder" {
            self.holder(target.value, entity, record)
        } else {
            field(target.value, "id")
        }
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
        if target.slug == "shareholder" {
            return self.holder(v, entity, date);
        }
        match (v["person"].is_string(), v["organization"].is_string()) {
            (true, false) => self.party(&v["person"]),
            (false, true) => self.party(&v["organization"]),
            _ => Err("a display name alone cannot identify a shareholder"),
        }
    }

    // Register entries may represent a remaining balance after transfers.
    // Compare explicit links, never assume that the full original lot remains.
    fn acquisition(
        &self,
        line: &Value,
        entity: &str,
        date: &str,
        party: &str,
        class: &str,
    ) -> Result<()> {
        let tx = self
            .get(field(line, "acquired_via")?, &["equity-transaction"])?
            .value;
        if day(field(line, "acquired_date")?)? > date
            || day(field(tx, "effective_date")?)? > date
            || self.owner(tx)? != entity
            || tx["status"] != "posted"
            || !tx["reversal_of"].is_null()
            || !tx["stock_class_ref"].is_null()
                && self.class(&tx["stock_class_ref"], entity)? != class
        {
            return Err("unresolved register acquisition");
        }
        let holder = match field(tx, "tx_type")? {
            "stock_transfer" => &tx["to_stakeholder"],
            "stock_issuance" => &tx["stakeholder_ref"],
            // Conversion and exercise records may describe other parties.
            _ => return Ok(()),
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
                self.acquisition(line, entity, date, party, unit)?;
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
        let mut agreed = None;
        for &doc in self.snapshots.get(&(entity, record)).into_iter().flatten() {
            if doc.slug == "cap-table" {
                let Ok(generated) = field(doc.value, "generated_at").and_then(day) else {
                    return Holdings::unknown(Ownership::Unresolved);
                };
                if generated > cutoff {
                    continue;
                }
                cap = true;
            }
            let Ok(actual) = self.positions(doc, entity, record, class) else {
                return Holdings::unknown(Ownership::Unresolved);
            };
            // Compare each issuer, class and party before grouping. Otherwise
            // opposite discrepancies in two classes can cancel each other.
            if agreed.as_ref().is_some_and(|previous| previous != &actual) {
                return Holdings::unknown(Ownership::Conflict);
            }
            agreed = Some(actual);
        }
        let Some(agreed) = agreed else {
            return Holdings::unknown(Ownership::NoSnapshot);
        };
        let mut units = BTreeMap::new();
        for ((party, _), amount) in agreed {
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
