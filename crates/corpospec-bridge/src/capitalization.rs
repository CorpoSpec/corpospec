//! Reconcile current holdings with dated share registers by issuer, class and
//! party. A register and the underlying posted issue are evidence of the same
//! units. Neither is an additional holding to add to the outstanding total.
use crate::{BridgeError::InvalidData, BridgeResult as Result, financial::date};
use corpospec_ontology::DilutionScenario;
use corpospec_types::{
    aggregate::EquityData,
    common::StatusActive,
    equity::{Stakeholder, StakeholderType},
    equity_transaction::EquityTxType,
    shareholder::{ShareholderKind, ShareholderStatus},
};
use std::collections::{BTreeMap, BTreeSet};

mod events;
use events::Events;

/// Let file-backed callers canonicalize IDs before comparing positions.
/// Only visit references used in the comparison. Never rewrite a document
/// ID, an institution's name, or arbitrary annotation text.
pub fn visit_equity_refs<E>(
    data: &mut EquityData,
    mut resolve: impl FnMut(&mut String) -> std::result::Result<(), E>,
) -> std::result::Result<(), E> {
    for class in &mut data.stock_classes {
        if let Some(id) = &mut class.entity {
            resolve(&mut id.0)?;
        }
        if let Some(id) = class.custom.as_mut().and_then(|c| c.entity.as_mut())
            && id.starts_with("entity/")
        {
            resolve(id)?;
        }
    }
    for holder in &mut data.stakeholders {
        for id in holder.person.iter_mut().chain(&mut holder.organization) {
            resolve(&mut id.0)?;
        }
        for lot in &mut holder.stock_holdings {
            resolve(&mut lot.stock_class.0)?;
        }
    }
    for holder in &mut data.shareholders {
        resolve(&mut holder.entity.0)?;
        resolve(&mut holder.party.0)?;
        for lot in &mut holder.holdings {
            resolve(&mut lot.share_class.0)?;
        }
    }
    for register in &mut data.share_registers {
        resolve(&mut register.entity.0)?;
        for entry in &mut register.entries {
            resolve(&mut entry.stock_class.0)?;
            resolve(&mut entry.holder.0)?;
            resolve(&mut entry.acquired_via.0)?;
        }
    }
    for tx in &mut data.transactions {
        resolve(&mut tx.entity.0)?;
        for id in [
            &mut tx.stock_class_ref,
            &mut tx.reversal_of,
            &mut tx.instrument_ref,
            &mut tx.option_plan_ref,
            &mut tx.stakeholder_ref,
            &mut tx.from_stakeholder,
            &mut tx.to_stakeholder,
        ]
        .into_iter()
        .flatten()
        {
            resolve(&mut id.0)?;
        }
    }
    Ok(())
}

/// Resolve local file aliases before matching holders. A standalone cap-table
/// extract can lack a roster. If a directory is present, references into it
/// must identify a real party of the expected kind. Full validation also
/// checks the records outside this scoped set.
pub fn resolve_equity_refs(
    data: &mut EquityData,
    aliases: &BTreeMap<String, String>,
) -> Result<()> {
    let mut ids = BTreeMap::new();
    let mut present = BTreeSet::new();
    for (path, id) in aliases {
        let Some(root) = corpospec_types::root_for_path(path) else {
            continue;
        };
        if !matches!(
            root.slug,
            "entity"
                | "person"
                | "investment-vehicle"
                | "stock-class"
                | "stakeholder"
                | "shareholder"
                | "equity-transaction"
                | "convertible-instrument-doc"
                | "option-plan"
                | "share-register"
        ) {
            continue;
        }
        present.insert(root.slug);
        if ids.insert(id.as_str(), root.slug).is_some() {
            return Err(InvalidData("Duplicate equity or party ID."));
        }
    }
    visit_equity_refs(data, |id| {
        if let Some(canonical) = aliases.get(id) {
            if ids.contains_key(id.as_str()) && canonical != id {
                return Err(InvalidData(
                    "An equity reference is ambiguous between a declared ID and a file path.",
                ));
            }
            id.clone_from(canonical);
        }
        Ok(())
    })?;
    let check = |id: &str, kinds: &[&str]| {
        let instance = ids.get(id);
        let collection = corpospec_types::root_for_path(id)
            .map(|r| r.slug)
            .or_else(|| id.starts_with("entity/").then_some("entity"));
        let valid = match (instance, collection) {
            (Some(kind), _) => kinds.contains(kind),
            (None, Some(kind)) => kinds.contains(&kind) && !present.contains(kind),
            (None, None) => !kinds.iter().any(|kind| present.contains(kind)),
        };
        if valid {
            Ok(())
        } else {
            Err(InvalidData(
                "Check the issuer or holder reference against the local entity and party records.",
            ))
        }
    };
    for class in &data.stock_classes {
        if let Some(id) = &class.entity {
            check(&id.0, &["entity"])?;
        }
        if let Some(id) = class.custom.as_ref().and_then(|c| c.entity.as_deref())
            && id.starts_with("entity/")
        {
            check(id, &["entity"])?;
        }
    }
    for h in &data.stakeholders {
        if let Some(id) = &h.person {
            check(&id.0, &["person"])?;
        }
        if let Some(id) = &h.organization {
            check(&id.0, &["entity", "investment-vehicle"])?;
        }
    }
    for h in &data.shareholders {
        check(&h.entity.0, &["entity"])?;
        check(&h.party.0, &["entity", "person"])?;
    }
    for id in data
        .share_registers
        .iter()
        .map(|r| &r.entity)
        .chain(data.transactions.iter().map(|t| &t.entity))
    {
        check(&id.0, &["entity"])?;
    }
    Ok(())
}

#[derive(Default, Debug)]
pub struct ShareCount {
    /// All issued units, including those held by the issuing entity.
    pub issued: u64,
    /// Issued units held by this issuer and excluded from dilution.
    pub treasury: u64,
    pub authorized: u64,
    pub reserved: u64,
}

impl ShareCount {
    /// Additional authorization needed for the issued and reserved shares.
    pub fn shortfall(&self) -> u64 {
        self.issued
            .saturating_sub(self.authorized.saturating_sub(self.reserved))
    }
}

pub struct CapTable<'a> {
    pub entity: Option<&'a str>,
    pub classes: BTreeMap<&'a str, ShareCount>,
    pub scenario: DilutionScenario,
    pub currency: Option<&'a str>,
    pub issued_shares: u64,
    pub treasury_shares: u64,
    pub reserved_shares: u64,
    pub register_as_of: Option<&'a str>,
    pub register_only: bool,
    pub has_positions: bool,
}

impl<'a> CapTable<'a> {
    fn new(entity: Option<&'a str>) -> Self {
        Self {
            entity,
            classes: BTreeMap::new(),
            currency: None,
            issued_shares: 0,
            treasury_shares: 0,
            reserved_shares: 0,
            register_as_of: None,
            register_only: false,
            has_positions: false,
            scenario: DilutionScenario {
                total_authorized: 0,
                total_outstanding: 0,
                founder_shares: 0,
                option_pool_shares: 0,
            },
        }
    }

    fn count(&mut self, class: &str, party: &str, quantity: u64, founder: bool) -> Result<()> {
        let c = self.classes.get_mut(class).ok_or(InvalidData(
            "Each stock holding needs a matching active stock class.",
        ))?;
        add(&mut c.issued, quantity)?;
        add(&mut self.issued_shares, quantity)?;
        // An organization can own both its own shares and another company's.
        // Match the party to the issuer of this specific class, never by name.
        if self.entity == Some(party) {
            add(&mut c.treasury, quantity)?;
            add(&mut self.treasury_shares, quantity)?;
        } else {
            add(&mut self.scenario.total_outstanding, quantity)?;
            if founder {
                add(&mut self.scenario.founder_shares, quantity)?;
            }
        }
        self.has_positions = true;
        Ok(())
    }

    /// Surplus authorization in a different class never cancels a deficit.
    pub fn authorization_deficit(&self) -> u64 {
        // Each reserve is bounded by the class authorization. The sum of
        // shortfalls therefore cannot exceed the checked issued total.
        self.classes.values().map(ShareCount::shortfall).sum()
    }
}

fn add(total: &mut u64, quantity: u64) -> Result<()> {
    *total = total
        .checked_add(quantity)
        .ok_or(InvalidData("Share counts exceed the supported total."))?;
    Ok(())
}

fn whole(n: f64) -> Result<u64> {
    if n.fract() != 0. || !(0.0..=9_007_199_254_740_991.).contains(&n) {
        return Err(InvalidData(
            "Provide nonnegative whole units in the exact integer range for share analytics.",
        ));
    }
    Ok(n as u64)
}

fn party(holder: &Stakeholder) -> Result<&str> {
    match (
        &holder.person,
        &holder.organization,
        &holder.organization_name,
    ) {
        (Some(id), None, None) | (None, Some(id), None) if !id.0.trim().is_empty() => Ok(&id.0),
        (None, None, Some(label)) if !label.trim().is_empty() => Ok(&holder.id.0),
        _ => Err(InvalidData(
            "Identify a stakeholder with exactly one person, organization or external organization name.",
        )),
    }
}

#[derive(Clone, Copy)]
struct Holder<'a> {
    party: &'a str,
    founder: bool,
    entity: Option<&'a str>,
}

type Class<'a> = BTreeMap<&'a str, Option<&'a str>>;

fn bind<'a>(classes: &mut Class<'a>, class: &str, issuer: &'a str) -> Result<()> {
    let owner = classes
        .get_mut(class)
        .ok_or(InvalidData("Unknown stock class."))?;
    if issuer.trim().is_empty() || owner.replace(issuer).is_some_and(|id| id != issuer) {
        return Err(InvalidData(
            "A stock class cannot belong to multiple issuing entities.",
        ));
    }
    Ok(())
}

/// Infer legacy class issuers only where the evidence is unambiguous.
fn issuers(equity: &EquityData) -> Result<Class<'_>> {
    let mut classes = BTreeMap::new();
    for class in &equity.stock_classes {
        if classes.insert(class.id.0.as_str(), None).is_some() {
            return Err(InvalidData("Duplicate stock class."));
        }
        if let Some(id) = &class.entity {
            bind(&mut classes, &class.id.0, &id.0)?;
        }
        if let Some(id) = class.custom.as_ref().and_then(|c| c.entity.as_deref())
            && id.starts_with("entity/")
        {
            bind(&mut classes, &class.id.0, id)?;
        }
    }
    for holder in &equity.shareholders {
        for holding in &holder.holdings {
            bind(&mut classes, &holding.share_class.0, &holder.entity.0)?;
        }
    }
    for register in &equity.share_registers {
        for entry in &register.entries {
            bind(&mut classes, &entry.stock_class.0, &register.entity.0)?;
        }
    }
    for tx in &equity.transactions {
        if tx.is_immutable()
            && let Some(id) = &tx.stock_class_ref
        {
            bind(&mut classes, &id.0, &tx.entity.0)?;
        }
    }
    let known: BTreeSet<_> = classes.values().filter_map(|id| *id).collect();
    if classes.values().any(Option::is_none) {
        if known.len() > 1 {
            return Err(InvalidData(
                "Specify an entity for every stock class in a group.",
            ));
        }
        for issuer in classes.values_mut() {
            *issuer = known.first().copied();
        }
    }
    Ok(classes)
}

// A holder may have multiple acquisition lots. Two documents claiming the
// same position need independent totals, not a sum across representations.
#[derive(Default)]
struct Position<'a> {
    legacy: Option<(&'a str, u64)>,
    direct: Option<(&'a str, u64)>,
    founder: bool,
    lots: Vec<(Option<&'a str>, u64)>,
}

impl<'a> Position<'a> {
    fn record(
        &mut self,
        id: &'a str,
        holder: Holder<'a>,
        quantity: u64,
        acquired: Option<&'a str>,
    ) -> Result<()> {
        if (self.legacy.is_some() || self.direct.is_some()) && self.founder != holder.founder {
            return Err(InvalidData("Holder records disagree on founder status."));
        }
        self.founder = holder.founder;
        let source = if holder.entity.is_some() {
            &mut self.direct
        } else {
            if let Some(day) = acquired {
                date(day)?;
            }
            self.lots.push((acquired, quantity));
            &mut self.legacy
        };
        let (old, total) = source.get_or_insert((id, 0));
        if *old != id {
            return Err(InvalidData(
                "Duplicate holder records for one party and class.",
            ));
        }
        add(total, quantity)
    }

    fn units(&self) -> Result<u64> {
        match (self.direct, self.legacy) {
            (Some((_, a)), Some((_, b))) if a != b => Err(InvalidData(
                "Shareholder and stakeholder positions disagree.",
            )),
            (Some((_, n)), _) | (_, Some((_, n))) => Ok(n),
            _ => Ok(0),
        }
    }
}

type Positions<'a> = BTreeMap<(&'a str, &'a str), Position<'a>>;
type Holders<'a> = BTreeMap<&'a str, Holder<'a>>;
type Tables<'a> = BTreeMap<Option<&'a str>, CapTable<'a>>;

fn holdings(equity: &EquityData) -> Result<(Holders<'_>, Positions<'_>)> {
    let mut holders = BTreeMap::new();
    let mut positions = Positions::new();
    for h in &equity.stakeholders {
        let owner = Holder {
            party: party(h)?,
            entity: None,
            founder: h.stakeholder_type == StakeholderType::Founder,
        };
        if holders.insert(h.id.0.as_str(), owner).is_some() {
            return Err(InvalidData("Duplicate holder ID."));
        }
        for lot in &h.stock_holdings {
            let quantity =
                u64::try_from(lot.quantity).map_err(|_| InvalidData("Negative share quantity."))?;
            positions
                .entry((&lot.stock_class.0, owner.party))
                .or_default()
                .record(
                    &h.id.0,
                    owner,
                    quantity,
                    lot.acquisition_date.as_ref().map(|d| d.0.as_str()),
                )?;
        }
    }
    for h in &equity.shareholders {
        if ![h.fully_diluted_voting_pct, h.fully_diluted_economic_pct]
            .iter()
            .all(|pct| (0.0..=100.0).contains(pct))
        {
            return Err(InvalidData(
                "Shareholder voting and economic percentages must be between zero and 100.",
            ));
        }
        if (h.kind == ShareholderKind::Treasury) != (h.entity == h.party) {
            return Err(InvalidData(
                "Use treasury for direct holdings where the issuer and holder are the same entity.",
            ));
        }
        let owner = Holder {
            party: &h.party.0,
            entity: Some(&h.entity.0),
            founder: h.kind == ShareholderKind::Founder,
        };
        if holders.insert(h.id.0.as_str(), owner).is_some() || owner.party.trim().is_empty() {
            return Err(InvalidData(
                "Use distinct shareholder IDs and an identified party.",
            ));
        }
        for lot in &h.holdings {
            let quantity = whole(lot.units)?;
            if !lot.voting_units.is_finite() || lot.voting_units < 0. {
                return Err(InvalidData("Shareholder voting units must be nonnegative."));
            }
            if h.status == ShareholderStatus::Exited && quantity > 0 {
                return Err(InvalidData(
                    "Exited shareholders cannot carry outstanding units.",
                ));
            }
            positions
                .entry((&lot.share_class.0, owner.party))
                .or_default()
                .record(&h.id.0, owner, quantity, None)?;
        }
    }
    Ok((holders, positions))
}

fn registers<'a>(
    equity: &'a EquityData,
    holders: &Holders<'a>,
    positions: &Positions<'a>,
    tables: &mut Tables<'a>,
) -> Result<()> {
    let events = Events::new(&equity.transactions, holders)?;
    let mut seen = BTreeSet::new();
    let mut closing_positions = BTreeMap::new();
    for register in &equity.share_registers {
        let issuer = Some(register.entity.0.as_str());
        let day = register.as_of.0.as_str();
        date(day)?;
        if !seen.insert((issuer, day)) {
            return Err(InvalidData(
                "Supply one share register per issuer and date.",
            ));
        }
        let table = tables
            .get_mut(&issuer)
            .ok_or(InvalidData("No active classes for this share register."))?;
        table.register_as_of = table.register_as_of.max(Some(day));
        table.register_only = !table.has_positions;
    }
    for register in &equity.share_registers {
        let issuer = Some(register.entity.0.as_str());
        let table = tables
            .get_mut(&issuer)
            .ok_or(InvalidData("Unknown register issuer."))?;
        let day = register.as_of.0.as_str();
        let latest = table.register_as_of == Some(day);
        let mut serials = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for row in &register.entries {
            let holder = *holders
                .get(row.holder.0.as_str())
                .ok_or(InvalidData("Unknown register holder."))?;
            let class = row.stock_class.0.as_str();
            let key = (class, holder.party);
            if !seen.insert(key)
                || row.quantity <= 0
                || holder.entity.is_some_and(|id| Some(id) != issuer)
                || row
                    .serial_numbers
                    .iter()
                    .any(|id| id.trim().is_empty() || !serials.insert(id))
            {
                return Err(InvalidData(
                    "Check register quantities, issuer, duplicate positions and certificate numbers.",
                ));
            }
            let tx = events.acquisition(&row.acquired_via.0, day)?;
            if latest && !events.active(tx, None) {
                return Err(InvalidData(
                    "The latest register cites a subsequently reversed acquisition. Supply a newer register.",
                ));
            }
            let recipient = match tx.tx_type {
                EquityTxType::StockTransfer => &tx.to_stakeholder,
                EquityTxType::StockIssuance
                | EquityTxType::OptionExercise
                | EquityTxType::WarrantExercise
                | EquityTxType::ConvertibleConversion
                | EquityTxType::StockClassConversion => &tx.stakeholder_ref,
                _ => return Err(InvalidData("The cited transaction does not convey shares.")),
            };
            let recipient = recipient.as_ref().and_then(|id| holders.get(id.0.as_str()));
            let quantity = row.quantity as u64;
            date(&row.acquired_date.0)?;
            if tx.entity != register.entity
                || tx.stock_class_ref.as_ref() != Some(&row.stock_class)
                || recipient.is_none_or(|h| {
                    h.party != holder.party
                        || h.founder != holder.founder
                        || h.entity.is_some_and(|id| Some(id) != issuer)
                })
                || row.acquired_date != tx.effective_date
                || row.acquired_date.0.as_str() > day
                || tx.quantity.map(whole).transpose()? != Some(quantity)
                || tx.certificate_no.as_ref().is_some_and(|n| {
                    !row.serial_numbers.is_empty() && !row.serial_numbers.contains(n)
                })
            {
                return Err(InvalidData(
                    "Register entry disagrees with its posted acquisition.",
                ));
            }
            if !latest {
                continue;
            }
            closing_positions.insert(key, quantity);
            if table.register_only {
                table.count(class, holder.party, quantity, holder.founder)?;
            } else if let Some(position) = positions.get(&key) {
                let current = position.units()?;
                let later: u64 = position
                    .lots
                    .iter()
                    .filter(|(d, _)| d.is_some_and(|d| d > day))
                    .map(|(_, n)| n)
                    .sum();
                let dated_mismatch = !position.lots.is_empty()
                    && !position.lots.iter().any(|(acquired, n)| {
                        *n > 0 && acquired.is_none_or(|d| d == row.acquired_date.0)
                    });
                if current - later != quantity
                    || holder.founder != position.founder
                    || dated_mismatch
                {
                    return Err(InvalidData(
                        "Register and current holdings disagree. Supply a newer register after ownership changes.",
                    ));
                }
            } else {
                return Err(InvalidData(
                    "A registered position is missing from current holdings.",
                ));
            }
        }
    }
    // Completeness works in both directions. An omitted founder cannot vanish
    // from a register dated after their documented acquisition.
    let dated_classes: BTreeMap<_, _> = tables
        .values()
        .filter_map(|table| {
            table
                .register_as_of
                .map(|day| table.classes.keys().map(move |class| (*class, day)))
        })
        .flatten()
        .collect();
    for (key, position) in positions {
        if let Some(day) = dated_classes.get(key.0)
            && !closing_positions.contains_key(key)
            && position
                .lots
                .iter()
                .any(|(acquired, n)| *n > 0 && acquired.is_some_and(|d| d <= *day))
        {
            return Err(InvalidData(
                "A dated holding is missing from the share register.",
            ));
        }
    }
    check_postings(&events, holders, positions, tables, &closing_positions)
}

// A register can include positions whose older history was never imported.
// Posted changes establish a lower bound, not an assumed zero opening balance.
// A split or reclassification changes the unit basis, so compare only later
// changes for that class. Do not mix its earlier units with newer quantities.
fn check_postings(
    events: &Events<'_>,
    holders: &Holders<'_>,
    positions: &Positions<'_>,
    tables: &Tables<'_>,
    closing: &BTreeMap<(&str, &str), u64>,
) -> Result<()> {
    use EquityTxType::*;
    let posted = events.changes();
    let mut rebased = BTreeMap::new();
    for tx in posted.clone() {
        let day = tx.effective_date.0.as_str();
        let Some(table) = tables.get(&Some(tx.entity.0.as_str())) else {
            continue;
        };
        if table.register_only && events.active(tx, table.register_as_of) != events.active(tx, None)
        {
            return Err(InvalidData(
                "A posted share change follows the only available register. Supply current holdings or a later register.",
            ));
        }
        if let Some(class) = &tx.stock_class_ref
            && matches!(
                tx.tx_type,
                StockSplit | StockReclassification | StockClassConversion
            )
        {
            for cutoff in [None, table.register_as_of] {
                if events.active(tx, cutoff) {
                    let latest = rebased.entry((class.0.as_str(), cutoff)).or_insert(day);
                    *latest = (*latest).max(day);
                }
            }
        }
    }

    let mut movements = BTreeMap::new();
    for tx in posted {
        let Some(class) = tx.stock_class_ref.as_ref().map(|id| id.0.as_str()) else {
            continue;
        };
        let Some(table) = tables.get(&Some(tx.entity.0.as_str())) else {
            continue;
        };
        if !table.classes.contains_key(class) {
            continue;
        }
        let (from, to) = match tx.tx_type {
            StockIssuance | OptionExercise | WarrantExercise | ConvertibleConversion => {
                (None, tx.stakeholder_ref.as_ref())
            }
            StockTransfer => (tx.from_stakeholder.as_ref(), tx.to_stakeholder.as_ref()),
            StockCancellation | StockRepurchase => (tx.stakeholder_ref.as_ref(), None),
            _ => continue,
        };
        let Some(n) = tx.quantity else { continue };
        let quantity = whole(n)?;
        if quantity == 0 {
            return Err(InvalidData(
                "Posted share changes require positive quantities.",
            ));
        }
        let mut endpoints = BTreeSet::new();
        for (reference, sign) in [(from, -1i128), (to, 1)] {
            let Some(id) = reference else { continue };
            let owner = holders
                .get(id.0.as_str())
                .ok_or(InvalidData("Unknown posted share holder."))?;
            if owner.entity.is_some_and(|id| id != tx.entity.0) || !endpoints.insert(owner.party) {
                return Err(InvalidData(
                    "Check the issuer and counterparty on the posted share change.",
                ));
            }
            let day = tx.effective_date.0.as_str();
            let cutoffs = table
                .register_as_of
                .map(Some)
                .into_iter()
                .chain((table.has_positions && !table.register_only).then_some(None));
            for cutoff in cutoffs {
                if !events.active(tx, cutoff)
                    || rebased.get(&(class, cutoff)).is_some_and(|d| day <= *d)
                {
                    continue;
                }
                let delta = movements
                    .entry(((class, owner.party), cutoff))
                    .or_insert(0i128);
                *delta = delta
                    .checked_add(sign * i128::from(quantity))
                    .ok_or(InvalidData(
                        "Posted share changes exceed the supported total.",
                    ))?;
            }
        }
    }
    for ((key, cutoff), net) in movements {
        let recorded = if cutoff.is_some() {
            closing.get(&key).copied()
        } else {
            positions.get(&key).map(Position::units).transpose()?
        }
        .unwrap_or_default();
        if net > i128::from(recorded) {
            return Err(InvalidData(
                "Posted acquisitions less disposals exceed the recorded position. Check current holdings and the latest register.",
            ));
        }
    }
    Ok(())
}

/// Build independent tables, preserving each issuer's currency and authority.
pub fn cap_tables(equity: &EquityData) -> Result<BTreeMap<Option<&str>, CapTable<'_>>> {
    let issuers = issuers(equity)?;
    let (holders, positions) = holdings(equity)?;
    let mut tables = Tables::new();
    for c in equity
        .stock_classes
        .iter()
        .filter(|c| c.status == StatusActive::Active)
    {
        let entity = issuers[c.id.0.as_str()];
        let table = tables
            .entry(entity)
            .or_insert_with(|| CapTable::new(entity));
        let authorized = u64::try_from(c.authorized_shares)
            .map_err(|_| InvalidData("Negative share authorization."))?;
        let reserved = c.reserved_shares.unwrap_or_default();
        if reserved > authorized {
            return Err(InvalidData(
                "Reserved shares exceed the class authorization.",
            ));
        }
        table.classes.insert(
            &c.id.0,
            ShareCount {
                authorized,
                reserved,
                issued: 0,
                treasury: 0,
            },
        );
        add(&mut table.scenario.total_authorized, authorized)?;
        add(&mut table.reserved_shares, reserved)?;
        if let Some(value) = &c.par_value {
            let code = value.currency.0.as_str();
            if code.len() != 3
                || !code.bytes().all(|b| b.is_ascii_uppercase())
                || table
                    .currency
                    .replace(code)
                    .is_some_and(|other| other != code)
            {
                return Err(InvalidData(
                    "Use a single three-letter currency for class par values within an issuer.",
                ));
            }
        }
    }
    for ((class, party), position) in &positions {
        let table = issuers
            .get(class)
            .and_then(|id| tables.get_mut(id))
            .ok_or(InvalidData(
                "Each stock holding needs a matching active stock class.",
            ))?;
        table.count(class, party, position.units()?, position.founder)?;
    }
    registers(equity, &holders, &positions, &mut tables)?;
    Ok(tables)
}

pub fn cap_table_for<'a>(equity: &'a EquityData, entity: Option<&str>) -> Result<CapTable<'a>> {
    let tables = cap_tables(equity)?;
    if let Some(requested) = entity {
        return tables
            .into_values()
            .find(|table| table.entity == Some(requested))
            .ok_or(InvalidData(
                "Select an issuing entity with active stock classes.",
            ));
    }
    if tables.len() > 1 {
        return Err(InvalidData(
            "Multiple issuing entities. Select one with --entity.",
        ));
    }
    Ok(tables
        .into_values()
        .next()
        .unwrap_or_else(|| CapTable::new(None)))
}

pub fn cap_table(equity: &EquityData) -> Result<CapTable<'_>> {
    cap_table_for(equity, None)
}
