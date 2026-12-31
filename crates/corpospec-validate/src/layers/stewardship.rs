//! Layer 4 checks for publication rights, scoped terms, retention and impact.
//! Layer 2 validates shapes, dates and scales. Layer 3 resolves typed edges.

use super::foundation::Record;
use super::stock::visible_label;
use chrono::{Months, NaiveDate};
use corpospec_types::common::{IsoCountry, PathRef};
use corpospec_types::consent_record::{ConsentState, StandaloneConsentRecord};
use corpospec_types::emissions_inventory::{EmissionScope, EmissionsInventory};
use corpospec_types::retention_schedule::{
    DispositionAction, RetentionSchedule, RetentionTrigger, ScheduleStatus,
};
use corpospec_types::stewardship::{
    BrandUse, ImpactObservation, KnowledgeTerm, Publication, PublicationOutlet, RetentionAction,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Use either a declared identity or a local, suffixless file path.
struct Graph<'a> {
    records: HashMap<&'a str, Record<'a>>,
    ambiguous: HashSet<&'a str>,
}

impl<'a> Graph<'a> {
    fn new(records: &[Record<'a>]) -> Self {
        let mut map = HashMap::new();
        let mut ambiguous = HashSet::new();
        for r in records {
            let path = r
                .path
                .strip_suffix(".yaml")
                .or_else(|| r.path.strip_suffix(".yml"))
                .unwrap_or(r.path);
            if map.insert(path, *r).is_some() {
                ambiguous.insert(path);
            }
        }
        for r in records {
            if let Some(id) = r.value["id"].as_str()
                && map.insert(id, *r).is_some_and(|prior| prior.path != r.path)
            {
                ambiguous.insert(id);
            }
        }
        Self {
            records: map,
            ambiguous,
        }
    }

    fn record(&self, key: &str) -> Option<Record<'a>> {
        self.records.get(key).copied()
    }

    fn get(&self, key: &PathRef) -> Option<&'a Value> {
        self.record(&key.0).map(|r| r.value)
    }

    fn canonical<'b>(&'b self, key: &'b str) -> &'b str {
        self.record(key)
            .and_then(|r| r.value["id"].as_str())
            .unwrap_or(key)
    }

    fn same(&self, left: &PathRef, right: &PathRef) -> bool {
        self.canonical(&left.0) == self.canonical(&right.0)
    }

    fn check_entity(
        &self,
        entity: &PathRef,
        key: &PathRef,
        field: &str,
        fail: &mut impl FnMut(&str),
    ) {
        if let Some(owner) = self.get(key).and_then(|v| v[field].as_str())
            && self.canonical(owner) != self.canonical(&entity.0)
        {
            fail(&format!("{} belongs to another entity", key.0));
        }
    }

    // Report callers may not have run Layer 3. Never choose between a
    // declared ID and another record at the same path.
    fn unique(&self, key: &str) -> Option<Record<'a>> {
        let record = self.record(key)?;
        let id = record.value["id"].as_str()?;
        (!key.contains(':')
            && crate::refs::validate_path_ref_shape(key).is_ok()
            && !self.ambiguous.contains(key)
            && !self.ambiguous.contains(id))
        .then_some(record)
    }

    fn measurement(
        &self,
        definition: Option<&PathRef>,
        entity: &PathRef,
        unit: &str,
        start: &str,
        end: &str,
    ) -> Result<(), &'static str> {
        let Some(link) = definition else {
            return Ok(());
        };
        let record = self
            .unique(&link.0)
            .ok_or("measurement needs an unambiguous local metric or KPI definition")?;
        let v = record.value;
        match record.slug {
            "metric" => {
                // These aggregates carry an artefact reference, not the
                // typed source records needed to reproduce a calculation.
                if !v["calculation"].is_null() {
                    return Err(
                        "calculated metrics require a metric observation with typed evidence",
                    );
                }
                if !v["unit"]
                    .as_str()
                    .is_some_and(|family| super::commerce::measurement_unit(family, unit))
                {
                    return Err("measurement unit must match the linked metric");
                }
            }
            "kpi-definition" => {
                let owner = v["entity"].as_str().and_then(|key| self.unique(key));
                let source = self.unique(&entity.0);
                if !owner
                    .zip(source)
                    .is_some_and(|(a, b)| a.slug == "entity" && a.path == b.path)
                {
                    return Err("KPI belongs to another entity or its owner is unresolved");
                }
                if !visible_label(unit) || v["unit"] != unit {
                    return Err("measurement unit must match the linked KPI exactly");
                }
                // ISO calendar dates are validated in Layer 2. Both
                // effective dates include the named day.
                if start > end
                    || v["effective_from"].as_str().is_none_or(|day| day > start)
                    || (!v["effective_to"].is_null()
                        && v["effective_to"].as_str().is_none_or(|day| day < end))
                {
                    return Err("measurement window must fit the KPI effective dates");
                }
            }
            _ => return Err("measurement must reference a metric or KPI definition"),
        }
        Ok(())
    }

    fn publication_definitions(&self, p: &Publication) -> Result<(), &'static str> {
        for m in &p.measurements {
            self.measurement(
                m.definition.as_ref(),
                &p.entity,
                &m.value.unit,
                &m.period_start.0,
                &m.period_end.0,
            )?;
        }
        Ok(())
    }

    fn impact_definition(&self, obs: &ImpactObservation) -> Result<(), &'static str> {
        self.measurement(
            obs.metric.as_ref(),
            &obs.entity,
            &obs.value.unit,
            &obs.period_start.0,
            &obs.period_end.0,
        )
    }
}

/// Check linked definitions in a schema-validated snapshot. These aggregates
/// cannot independently establish coverage of a metric observation.
pub(super) fn check_linked_measurements(records: &[Record<'_>]) -> Result<(), &'static str> {
    let graph = Graph::new(records);
    for r in records {
        match r.slug {
            "publication" => {
                let p = Publication::deserialize(r.value)
                    .map_err(|_| "cannot read publication measurements")?;
                graph.publication_definitions(&p)?;
            }
            "impact-observation" => {
                let obs = ImpactObservation::deserialize(r.value)
                    .map_err(|_| "cannot read impact measurement")?;
                graph.impact_definition(&obs)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn duplicate<'a>(mut values: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    values.any(|value| !seen.insert(value))
}

fn duplicate_territory(territories: &[IsoCountry]) -> bool {
    duplicate(territories.iter().map(|region| region.0.as_str()))
}

// A work can be syndicated. The channel earning a campaign must be the
// publishing channel or the channel of the original video when both are
// known. A mailing list or a draft need not supply either.
fn publication_credit(
    graph: &Graph<'_>,
    p: &Publication,
    outlet: &PublicationOutlet,
    fail: &mut impl FnMut(&str),
) {
    let deal = p.sponsorship.as_ref().and_then(|key| graph.get(key));
    let stream = p.revenue_stream.as_ref().and_then(|key| graph.get(key));
    let video = p
        .work
        .as_ref()
        .and_then(|key| graph.record(&key.0))
        .filter(|record| record.slug == "video");

    // Platform ad revenue can coexist with a sponsorship on the same work.
    // Compare the credited bucket only when it represents a sponsorship.
    let sponsored =
        stream.is_some_and(|s| s["kind"] == "sponsorship" || !s["sponsorship"].is_null());
    if sponsored
        && let Some(key) = &p.revenue_stream
        && let Some(declared) = deal.and_then(|v| v["associated_revenue_stream"].as_str())
        && graph.canonical(declared) != graph.canonical(&key.0)
    {
        fail("publication and sponsorship identify different revenue streams");
    }
    if let Some(key) = &p.sponsorship
        && let Some(declared) = stream.and_then(|v| v["sponsorship"].as_str())
        && graph.canonical(declared) != graph.canonical(&key.0)
    {
        fail("publication and revenue stream identify different sponsorships");
    }
    // A list of delivered videos may legitimately omit a future placement.
    if p.published_on.is_some()
        && let Some(work) = video.and_then(|r| r.value["id"].as_str())
        && let Some(videos) = deal.and_then(|v| v["associated_videos"].as_array())
        && !videos.is_empty()
        && !videos
            .iter()
            .filter_map(Value::as_str)
            .any(|id| graph.canonical(id) == graph.canonical(work))
    {
        fail("publication work is missing from the sponsorship's associated videos");
    }

    let original = video.and_then(|r| r.value["channel"].as_str());
    let channel = outlet.channel.as_ref().map(|r| graph.canonical(&r.0));
    let mut credited = None;
    for key in [deal, stream]
        .into_iter()
        .flatten()
        .filter_map(|v| v["channel"].as_str())
    {
        let id = graph.canonical(key);
        if sponsored && credited.replace(id).is_some_and(|prior| prior != id) {
            fail("sponsorship and revenue stream credit different channels");
        }
        if channel.is_some_and(|outlet| outlet != id)
            && !original.is_some_and(|source| graph.canonical(source) == id)
        {
            fail("credited channel differs from the publication outlet and original video");
        }
        if let Some(owner) = graph
            .record(key)
            .and_then(|r| r.value["entity_id"].as_str())
            && graph.canonical(owner) != graph.canonical(&p.entity.0)
        {
            fail("publication credits a channel belonging to another entity");
        }
    }
}

fn publication(graph: &Graph<'_>, p: &Publication, fail: &mut impl FnMut(&str)) {
    if let Err(message) = graph.publication_definitions(p) {
        fail(message);
    }
    // A published date supersedes the plan, which may legitimately have moved.
    let release = p.published_on.as_ref().or(p.scheduled_for.as_ref());
    if let Some(day) = &p.withdrawn_on
        && p.published_on.as_ref().is_none_or(|start| day.0 < start.0)
    {
        fail("withdrawn_on requires an earlier or same-day publication");
    }
    if duplicate(p.brand_uses.iter().map(|r| graph.canonical(&r.0)))
        || duplicate(p.contributors.iter().map(|r| graph.canonical(&r.0)))
    {
        fail("duplicate brand use or contributor");
    }
    let mut seen = HashSet::new();
    let mut units = HashMap::new();
    for m in &p.measurements {
        if m.period_start.0 > m.period_end.0
            || p.published_on
                .as_ref()
                .is_none_or(|start| m.period_start.0 < start.0)
        {
            fail(
                "measurement window must start on or after actual publication and end on or after its start",
            );
        }
        let name = m
            .definition
            .as_ref()
            .map(|d| graph.canonical(&d.0))
            .unwrap_or(m.name.trim());
        if !seen.insert((name, &m.period_start.0, &m.period_end.0)) {
            fail("duplicate measurement for the same metric and window");
        }
        if units
            .insert(name, &m.value.unit)
            .is_some_and(|previous| previous != &m.value.unit)
        {
            fail("measurement unit changed for the same metric");
        }
    }
    if let Some(invoice) = &p.invoice {
        graph.check_entity(&p.entity, invoice, "entity", fail);
    }
    graph.check_entity(&p.entity, &p.outlet, "entity", fail);
    let Some(outlet) = graph
        .get(&p.outlet)
        .and_then(|v| PublicationOutlet::deserialize(v).ok())
    else {
        fail("release requires a readable publication outlet");
        return;
    };
    publication_credit(graph, p, &outlet, fail);
    if let Some(day) = release
        && (outlet.opened_on.is_some_and(|open| day.0 < open.0)
            || outlet.closed_on.is_some_and(|close| day.0 > close.0))
    {
        fail("release date is outside the outlet's operating dates");
    }
    for key in &p.brand_uses {
        let Some(grant) = graph.get(key).and_then(|v| BrandUse::deserialize(v).ok()) else {
            fail("unreadable brand use");
            continue;
        };
        if !graph.same(&grant.entity, &p.entity) || grant.medium != outlet.medium {
            fail("brand use does not cover this entity and medium");
        }
        if !grant.territories.is_empty()
            && (outlet.territories.is_empty()
                || outlet
                    .territories
                    .iter()
                    .any(|place| !grant.territories.contains(place)))
        {
            fail("outlet territories must be declared and covered by the brand use");
        }
        if release.is_some_and(|date| !grant.effective_on(date)) {
            fail("brand use is not effective on the release date");
        }
    }
}

fn retention(graph: &Graph<'_>, a: &RetentionAction, fail: &mut impl FnMut(&str)) {
    // Reasons can include line breaks and combining or joining characters.
    // Require at least one visible character without repeating private text.
    static VISIBLE_TEXT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"[^\p{Cc}\p{Cf}\p{Z}\p{M}\p{Default_Ignorable_Code_Point}\u{2800}]")
            .expect("visible reason character classes")
    });
    if !visible_label(&a.batch) {
        fail("a retention action needs a visible batch identifier");
    }
    graph.check_entity(&a.entity, &a.asset, "entity", fail);
    graph.check_entity(&a.entity, &a.schedule, "entity", fail);
    if let Some(key) = &a.processing_record {
        graph.check_entity(&a.entity, key, "entity", fail);
    }
    if let Some(key) = &a.consent {
        graph.check_entity(&a.entity, key, "controller", fail);
    }
    if a.triggered_on.0 > a.due_on.0 {
        fail("due_on is before triggered_on");
    }
    if let Some(done) = &a.completion {
        if done.completed_on.0 < a.due_on.0 {
            fail("completion predates the retention deadline");
        }
        if !visible_label(&done.evidence.0) {
            fail("disposition needs a visible completion evidence reference");
        }
    }
    for hold in &a.holds {
        if !VISIBLE_TEXT.is_match(&hold.reason) {
            fail("a hold needs a visible reason");
        }
        if !visible_label(&hold.evidence.0)
            || hold
                .release_evidence
                .as_ref()
                .is_some_and(|e| !visible_label(&e.0))
        {
            fail("placement and release need visible hold evidence references");
        }
        if hold.released_on.is_some() != hold.release_evidence.is_some()
            || hold
                .released_on
                .as_ref()
                .is_some_and(|day| day.0 < hold.placed_on.0)
        {
            fail("a hold release needs both evidence and a date on or after placement");
        }
        if let Some(done) = &a.completion
            && hold
                .released_on
                .as_ref()
                .is_none_or(|day| day.0 > done.completed_on.0)
        {
            fail("completion requires every hold to be released by the completion date");
        }
    }
    let Some(policy) = graph
        .get(&a.schedule)
        .and_then(|v| RetentionSchedule::deserialize(v).ok())
    else {
        fail("action requires a readable retention schedule");
        return;
    };
    if policy.status == ScheduleStatus::Draft || policy.effective_from.0 > a.triggered_on.0 {
        fail("retention schedule was not effective at the trigger");
    }
    if !policy
        .covers_assets
        .iter()
        .any(|key| graph.same(key, &a.asset))
    {
        fail("asset is outside schedule coverage");
    }
    if let Some(key) = &a.processing_record
        && !policy.ropa_refs.is_empty()
        && !policy
            .ropa_refs
            .iter()
            .any(|record| graph.same(record, key))
    {
        fail("processing record is outside schedule coverage");
    }
    if !policy.supports_legal_hold && !a.holds.is_empty() {
        fail("this schedule does not support holds");
    }
    if policy.disposition == DispositionAction::NoAction {
        fail("an indefinite schedule cannot be used for a dated disposition");
    }
    if let Some(done) = &a.completion
        && done.disposition != policy.disposition
    {
        fail("completed disposition differs from the schedule");
    }
    let deadline = a.triggered_on.0.parse::<NaiveDate>().ok().and_then(|day| {
        day.checked_add_months(Months::new(policy.retention_months.try_into().ok()?))
    });
    if deadline.is_none_or(|day| day.to_string() != a.due_on.0) {
        fail("due_on must equal triggered_on plus the schedule's calendar months");
    }
    if policy.trigger == RetentionTrigger::ConsentWithdrawal {
        let consent = a.consent.as_ref().and_then(|key| graph.get(key));
        if !consent
            .is_some_and(|c| c["state"] == "withdrawn" && c["withdrawn_at"] == a.triggered_on.0)
        {
            fail("consent withdrawal trigger requires a linked withdrawal on triggered_on");
        }
    }
}

fn impact(graph: &Graph<'_>, obs: &ImpactObservation, fail: &mut impl FnMut(&str)) {
    if let Err(message) = graph.impact_definition(obs) {
        fail(message);
    }
    if obs.period_end.0 < obs.period_start.0 {
        fail("reversed observation period");
    }
    if obs.target.is_some() && obs.target_met().is_none() {
        fail("target must use the observed unit and a supported scale");
    }
    if let Some(key) = &obs.baseline {
        graph.check_entity(&obs.entity, key, "entity", fail);
        if let Some(base) = graph.get(key) {
            if base["period_end"]
                .as_str()
                .is_none_or(|day| day >= obs.period_start.0.as_str())
            {
                fail("baseline must end before the observation starts");
            }
            if base["boundary"] != obs.boundary
                || base["indicator"] != obs.indicator
                || base["value"]["unit"] != obs.value.unit
            {
                fail("baseline must use the same boundary, indicator and unit");
            }
        }
    }
    if let Some(key) = &obs.disclosure {
        graph.check_entity(&obs.entity, key, "entity", fail);
        if let Some(d) = graph.get(key)
            && (d["reporting_period_start"]
                .as_str()
                .is_some_and(|day| day > obs.period_start.0.as_str())
                || d["reporting_period_end"]
                    .as_str()
                    .is_some_and(|day| day < obs.period_end.0.as_str()))
        {
            fail("observation falls outside the disclosure period");
        }
    }
}

fn consent(c: &StandaloneConsentRecord, fail: &mut impl FnMut(&str)) {
    let granted = c.granted_at.is_some();
    let valid = match c.state {
        ConsentState::Granted => granted && c.withdrawn_at.is_none(),
        ConsentState::Expired => granted && c.expires_at.is_some() && c.withdrawn_at.is_none(),
        ConsentState::Withdrawn => granted && c.withdrawn_at.is_some(),
        ConsentState::Declined | ConsentState::PendingConfirmation => {
            !granted && c.withdrawn_at.is_none()
        }
    };
    if !valid {
        fail("consent state conflicts with the grant, withdrawal or expiry dates");
    }
    if let Some(start) = &c.granted_at
        && (c.withdrawn_at.as_ref().is_some_and(|day| day.0 < start.0)
            || c.expires_at.as_ref().is_some_and(|day| day.0 < start.0)
            || c.retention_until.0 < start.0)
    {
        fail("withdrawal, expiry and retention cannot predate consent");
    }
    if c.withdrawn_at
        .as_ref()
        .is_some_and(|day| day.0 > c.retention_until.0)
    {
        fail("consent evidence retention ends before withdrawal");
    }
}

fn inventory(i: &EmissionsInventory, fail: &mut impl FnMut(&str)) {
    if i.reporting_period_end.0 < i.reporting_period_start.0 {
        fail("reversed inventory period");
    }
    for (n, line) in i.lines.iter().enumerate() {
        if (line.scope == EmissionScope::Scope2) != line.scope2_method.is_some()
            || (line.scope == EmissionScope::Scope3) != line.scope3_category.is_some()
        {
            fail(&format!(
                "lines[{n}] must specify a method only for Scope 2 and a category only for Scope 3"
            ));
        }
        // Legacy float inputs. Allow half a gram of rounding and normal
        // binary error, not silent discrepancies measured in tonnes.
        if line.activity_quantity < 0.0 || line.emission_factor_kg_co2e < 0.0 || line.tco2e < 0.0 {
            fail(&format!(
                "lines[{n}] needs nonnegative activity, factor and gross emissions"
            ));
        }
        let tonnes = line.activity_quantity * line.emission_factor_kg_co2e / 1_000.0;
        if !tonnes.is_finite()
            || !line.tco2e.is_finite()
            || (line.tco2e - tonnes).abs() > 0.000_000_5 + tonnes.abs() * 8.0 * f64::EPSILON
        {
            fail(&format!(
                "lines[{n}].tco2e differs from activity_quantity × emission_factor_kg_co2e / 1000"
            ));
        }
    }
}

// JSON Schema accepts integer-valued decimals such as 12.0. A typed
// decoder can reject those, or integers wider than a Rust field. Always
// report that mismatch, so a failed decode cannot suppress domain checks.
fn decode<T: serde::de::DeserializeOwned>(
    r: &Record<'_>,
    fail: &mut impl FnMut(&str),
) -> Option<T> {
    T::deserialize(r.value)
        .map_err(|_| fail(&format!("cannot decode typed {} record", r.slug)))
        .ok()
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let graph = Graph::new(records);
    let mut batches = HashSet::new();
    let mut terms = Vec::new();

    for r in records {
        let mut fail = |detail: &str| errors.push(format!("Layer 4: {}: {detail}", r.path));
        match r.slug {
            "brand-use" => {
                if let Some(g) = decode::<BrandUse>(r, &mut fail) {
                    if g.valid_until
                        .is_some_and(|end| end.0 < g.valid_from.0 || end.0 < g.approved_on.0)
                        || g.withdrawn_on.is_some_and(|day| day.0 < g.approved_on.0)
                    {
                        fail("brand use end or withdrawal precedes approval or validity");
                    }
                    if duplicate_territory(&g.territories) {
                        fail("duplicate brand territory");
                    }
                    if let Some(catalog) = g.catalog.as_ref().and_then(|key| graph.get(key))
                        && catalog["assets"].as_array().is_none_or(|assets| {
                            assets.iter().filter(|v| v["slug"] == g.asset).count() != 1
                        })
                    {
                        fail("asset must identify one unique slug in the linked catalog");
                    }
                }
            }
            "publication-outlet" => {
                if let Some(o) = decode::<PublicationOutlet>(r, &mut fail) {
                    if let (Some(start), Some(end)) = (o.opened_on, o.closed_on)
                        && end.0 < start.0
                    {
                        fail("outlet closes before opening");
                    }
                    if duplicate_territory(&o.territories) {
                        fail("duplicate outlet territory");
                    }
                    if let Some(channel) = &o.channel {
                        graph.check_entity(&o.entity, channel, "entity_id", &mut fail);
                    }
                }
            }
            "publication" => {
                if let Some(p) = decode::<Publication>(r, &mut fail) {
                    publication(&graph, &p, &mut fail);
                }
            }
            "retention-action" => {
                if let Some(a) = decode::<RetentionAction>(r, &mut fail) {
                    retention(&graph, &a, &mut fail);
                    let key = (
                        graph.canonical(&a.schedule.0).to_owned(),
                        graph.canonical(&a.asset.0).to_owned(),
                        a.batch.trim().to_owned(),
                    );
                    if !batches.insert(key) {
                        fail("duplicate retention batch for this asset and schedule");
                    }
                }
            }
            "knowledge-term" => {
                if let Some(t) = decode::<KnowledgeTerm>(r, &mut fail) {
                    if t.retired_on
                        .as_ref()
                        .is_some_and(|day| day.0 <= t.effective_from.0)
                        || t.review_due
                            .as_ref()
                            .is_some_and(|day| day.0 < t.effective_from.0)
                    {
                        fail("term retirement or review date conflicts with effective_from");
                    }
                    let scope = (
                        graph.canonical(&t.entity.0).to_owned(),
                        t.context.trim().to_lowercase(),
                        t.language.trim().to_lowercase(),
                    );
                    for label in std::iter::once(t.term).chain(t.aliases) {
                        terms.push((
                            (scope.clone(), label.trim().to_lowercase()),
                            t.effective_from.0.clone(),
                            t.retired_on.as_ref().map(|v| v.0.clone()),
                            r.path,
                        ));
                    }
                }
            }
            "impact-observation" => {
                if let Some(o) = decode::<ImpactObservation>(r, &mut fail) {
                    impact(&graph, &o, &mut fail);
                }
            }
            "consent-record" => {
                if let Some(c) = decode::<StandaloneConsentRecord>(r, &mut fail) {
                    consent(&c, &mut fail);
                }
            }
            "emissions-inventory" => {
                if let Some(i) = decode::<EmissionsInventory>(r, &mut fail) {
                    inventory(&i, &mut fail);
                }
            }
            "retention-schedule" => {
                if let Some(policy) = decode::<RetentionSchedule>(r, &mut fail)
                    && policy.retention_months < 0
                {
                    fail("negative retention_months");
                }
            }
            _ => {}
        }
    }

    // Within one meaning scope, consecutive definitions may touch but not overlap.
    terms.sort_unstable();
    for pair in terms.windows(2) {
        let (prior, next) = (&pair[0], &pair[1]);
        if prior.0 == next.0 && prior.2.as_ref().is_none_or(|end| next.1 < *end) {
            errors.push(format!(
                "Layer 4: {}: term or alias overlaps a definition in {}",
                next.3, prior.3
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schemas::schema_for_path;
    use serde_json::json;
    use std::{fs, path::Path};

    const USE: &str = "brand/uses/course-letter";
    const OUTLET: &str = "creator/outlets/course-letter";
    const RELEASE: &str = "creator/publications/week-one";
    const TERM: &str = "knowledge/terms/annual-recurring-revenue";
    const ACTION: &str = "privacy/retention-actions/withdrawal-evidence";
    const SCHEDULE: &str = "privacy/retention/withdrawal-evidence";
    const CONSENT: &str = "privacy/consents/guardian-17";
    const IMPACT: &str = "sustainability/observations/planted-area";

    fn example(company: &str, id: &str) -> Value {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(company)
            .join(format!("{id}.yaml"));
        serde_yaml::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    fn errors(items: &[&Value]) -> Vec<String> {
        let files: Vec<_> = items
            .iter()
            .map(|v| format!("{}.yaml", v["id"].as_str().unwrap()))
            .collect();
        let records: Vec<_> = files
            .iter()
            .zip(items)
            .map(|(path, value)| Record {
                path,
                value,
                slug: schema_for_path(path).unwrap(),
            })
            .collect();
        let mut out = Vec::new();
        validate(&records, &mut out);
        out
    }

    fn passes(items: &[&Value]) {
        let out = errors(items);
        assert!(out.is_empty(), "{out:?}");
    }

    fn fails(items: &[&Value], expected: &str) {
        let out = errors(items);
        assert!(
            out.iter().any(|msg| msg.contains(expected)),
            "{expected}: {out:?}"
        );
    }

    #[test]
    fn all_six_roots_round_trip_and_reject_unknown_fields() {
        fn check<T: serde::de::DeserializeOwned + serde::Serialize + schemars::JsonSchema>(
            company: &str,
            id: &str,
        ) {
            let mut doc = example(company, id);
            let schema = serde_json::to_value(schemars::schema_for!(T)).unwrap();
            let validator = jsonschema::draft202012::new(&schema).unwrap();
            assert!(validator.is_valid(&doc), "{id}");
            let typed = T::deserialize(&doc).unwrap();
            assert_eq!(serde_json::to_value(typed).unwrap(), doc);
            doc["typo"] = true.into();
            assert!(!validator.is_valid(&doc), "{id}");
            assert!(T::deserialize(&doc).is_err());
        }
        check::<BrandUse>("creator-acme", USE);
        check::<PublicationOutlet>("creator-acme", OUTLET);
        check::<Publication>("creator-acme", RELEASE);
        check::<KnowledgeTerm>("acme", TERM);
        check::<RetentionAction>("swim", ACTION);
        check::<ImpactObservation>("fieldwork", IMPACT);
        let mut doc = example("creator-acme", RELEASE);
        doc["measurements"][0]["recipient"] = "individual".into();
        assert!(Publication::deserialize(&doc).is_err());
    }

    #[test]
    fn asset_identity_and_permission_scope_cannot_be_inferred() {
        let grant = example("acme", "brand/uses/launch-wordmark");
        let mut catalog = example("acme", "brand/asset-catalog");
        passes(&[&grant, &catalog]);
        catalog["assets"][0]["slug"] = "wordmark".into();
        fails(&[&grant, &catalog], "unique slug");
        catalog["assets"] = json!([]);
        fails(&[&grant, &catalog], "unique slug");

        let mut grant = example("creator-acme", USE);
        let mut outlet = example("creator-acme", OUTLET);
        let issue = example("creator-acme", RELEASE);
        passes(&[&grant, &outlet, &issue]);
        grant["territories"] = json!(["CA"]);
        fails(&[&grant, &outlet, &issue], "territories");
        outlet["territories"] = json!(["CA", "US"]);
        fails(&[&grant, &outlet, &issue], "territories");
        outlet["territories"] = json!(["CA"]);
        passes(&[&grant, &outlet, &issue]);
        grant["valid_until"] = "2026-06-02".into();
        passes(&[&grant, &outlet, &issue]);
        grant["withdrawn_on"] = "2026-06-02".into();
        fails(&[&grant, &outlet, &issue], "release date");
        grant["withdrawn_on"] = "2026-06-03".into();
        grant["medium"] = "radio".into();
        fails(&[&grant, &outlet, &issue], "medium");
        grant["medium"] = "email".into();
        grant["entity"] = "entity/other".into();
        fails(&[&grant, &outlet, &issue], "entity");
    }

    #[test]
    fn publication_supports_drafts_and_separates_plans_from_actuals() {
        let mut outlet = example("creator-acme", OUTLET);
        let mut issue = example("creator-acme", RELEASE);
        issue["published_on"] = Value::Null;
        fails(&[&outlet, &issue], "actual publication");
        issue["measurements"] = json!([]);
        issue["scheduled_for"] = Value::Null;
        issue["brand_uses"] = json!([]);
        passes(&[&outlet, &issue]);
        issue["withdrawn_on"] = "2026-06-01".into();
        fails(&[&outlet, &issue], "withdrawn_on");
        issue = example("creator-acme", RELEASE);
        issue["measurements"][0]["period_start"] = "2026-05-31".into();
        fails(&[&outlet, &issue], "actual publication");
        issue["measurements"][0]["period_start"] = "2026-06-02".into();
        let first = issue["measurements"][0].clone();
        issue["measurements"].as_array_mut().unwrap().push(first);
        fails(&[&outlet, &issue], "duplicate measurement");
        issue["measurements"][1]["period_end"] = "2026-06-04".into();
        issue["measurements"][1]["value"]["unit"] = "people".into();
        fails(&[&outlet, &issue], "unit changed");
        outlet["closed_on"] = "2026-06-01".into();
        fails(&[&outlet, &issue], "operating dates");
        outlet["entity"] = "entity/other".into();
        fails(&[&outlet, &issue], "another entity");
    }

    #[test]
    fn sponsored_placements_follow_the_actual_video_and_reciprocal_stream_links() {
        let load = |id| example("creator-acme", id);
        let release = load("creator/publications/trial-cohorts");
        let outlet = load("creator/outlets/main-video");
        let video = load("creator/videos/trial-cohorts");
        let deal = load("creator/sponsorships/2026-q3-pipeline-deal");
        let stream = load("creator/revenue-streams/pipeline-campaign");
        let metric = load("metrics/definitions/video-views");
        passes(&[&release, &outlet, &video, &deal, &stream, &metric]);

        let mut wrong = deal.clone();
        wrong["associated_videos"] = json!(["creator/videos/refund-ledger"]);
        fails(
            &[&release, &outlet, &video, &wrong, &stream, &metric],
            "associated videos",
        );
        wrong["associated_videos"] = json!([]);
        // Incomplete or planned deliveries need not have an association list.
        passes(&[&release, &outlet, &video, &wrong, &stream, &metric]);
        wrong["associated_revenue_stream"] = "creator/revenue-streams/sponsorships-q2".into();
        fails(
            &[&release, &outlet, &video, &wrong, &stream, &metric],
            "revenue stream",
        );

        let mut wrong = stream.clone();
        wrong["sponsorship"] = "creator/sponsorships/2026-q2-techbrand".into();
        fails(
            &[&release, &outlet, &video, &deal, &wrong, &metric],
            "sponsorship",
        );
        wrong["sponsorship"] = Value::Null;
        passes(&[&release, &outlet, &video, &deal, &wrong, &metric]);
        wrong["channel"] = "creator/channels/other".into();
        fails(
            &[&release, &outlet, &video, &deal, &wrong, &metric],
            "channel",
        );
    }

    #[test]
    fn planned_episodes_and_parallel_ad_revenue_are_valid() {
        let load = |id| example("creator-acme", id);
        let mut release = load("creator/publications/trial-cohorts");
        let outlet = load("creator/outlets/main-video");
        let video = load("creator/videos/trial-cohorts");
        let mut deal = load("creator/sponsorships/2026-q3-pipeline-deal");
        let ads = load("creator/revenue-streams/ads");
        let metric = load("metrics/definitions/video-views");
        release["revenue_stream"] = ads["id"].clone();
        passes(&[&release, &outlet, &video, &deal, &ads, &metric]);
        release["scheduled_for"] = release["published_on"].take();
        release["measurements"] = json!([]);
        deal["associated_videos"] = json!(["creator/videos/refund-ledger"]);
        passes(&[&release, &outlet, &video, &deal, &ads]);
    }

    #[test]
    fn placement_links_resolve_a_video_by_id_and_registered_path() {
        let mut release = example("creator-acme", "creator/publications/trial-cohorts");
        let outlet = example("creator-acme", "creator/outlets/main-video");
        let video = example("creator-acme", "creator/videos/trial-cohorts");
        let deal = example("creator-acme", "creator/sponsorships/2026-q3-pipeline-deal");
        let metric = example("creator-acme", "metrics/definitions/video-views");
        release["work"] = "creator/videos/copied".into();
        let records = [
            Record {
                path: "metrics/definitions/video-views.yaml",
                value: &metric,
                slug: "metric",
            },
            Record {
                path: "creator/publications/trial-cohorts.yaml",
                value: &release,
                slug: "publication",
            },
            Record {
                path: "creator/outlets/main-video.yaml",
                value: &outlet,
                slug: "publication-outlet",
            },
            Record {
                path: "creator/videos/copied.yaml",
                value: &video,
                slug: "video",
            },
            Record {
                path: "creator/sponsorships/2026-q3-pipeline-deal.yaml",
                value: &deal,
                slug: "sponsorship",
            },
        ];
        let mut out = Vec::new();
        validate(&records, &mut out);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn cross_posts_may_reuse_work_but_cannot_claim_an_unrelated_channel() {
        let load = |id| example("creator-acme", id);
        let mut release = load("creator/publications/trial-cohorts");
        let mut outlet = load("creator/outlets/main-video");
        let video = load("creator/videos/trial-cohorts");
        let mut deal = load("creator/sponsorships/2026-q3-pipeline-deal");
        let mut channel = load("creator/channels/main-channel");
        outlet["channel"] = "creator/channels/second".into();
        release["published_on"] = "2026-09-11".into();
        release["measurements"] = json!([]);
        // A later distribution does not change the original video's channel or date.
        passes(&[&release, &outlet, &video, &deal, &channel]);
        channel["entity_id"] = "entity/other".into();
        fails(
            &[&release, &outlet, &video, &deal, &channel],
            "another entity",
        );
        deal["channel"] = "creator/channels/unrelated".into();
        fails(&[&release, &outlet, &video, &deal], "channel");
        release["sponsorship"] = Value::Null;
        release["revenue_stream"] = Value::Null;
        passes(&[&release, &outlet, &video, &channel]);
    }

    #[test]
    fn sponsorship_context_for_an_email_need_not_appear_in_a_video_list() {
        let mut letter = example("creator-acme", RELEASE);
        let grant = example("creator-acme", USE);
        let outlet = example("creator-acme", OUTLET);
        let product = example("creator-acme", "creator/digital-products/agentic-os-cohort");
        let deal = example("creator-acme", "creator/sponsorships/2026-q3-pipeline-deal");
        letter["sponsorship"] = deal["id"].clone();
        letter["revenue_stream"] = Value::Null;
        passes(&[&letter, &grant, &outlet, &product, &deal]);
    }

    // The report guard and the validation layer must agree on each link.
    fn linked(items: &[(&str, &Value)]) -> Result<(), &'static str> {
        let records: Vec<_> = items
            .iter()
            .map(|&(path, value)| Record {
                path,
                value,
                slug: schema_for_path(path).unwrap(),
            })
            .collect();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        let result = check_linked_measurements(&records);
        match result {
            Ok(()) => assert!(errors.is_empty(), "{errors:?}"),
            Err(message) => assert!(errors.iter().any(|e| e.ends_with(message)), "{errors:?}"),
        }
        result
    }

    #[test]
    fn publication_kpi_needs_the_owner_exact_unit_and_whole_window() {
        let mut issue = example("creator-acme", RELEASE);
        let grant = example("creator-acme", USE);
        let outlet = example("creator-acme", OUTLET);
        let company = example("creator-acme", "entity/company");
        let other = json!({"id":"entity/other"});
        let kpi = json!({
            "id":"metrics/kpis/deliveries", "entity":"entity/company", "unit":"messages",
            "effective_from":"2026-06-02", "effective_to":"2026-06-03"
        });
        let check = |issue: &Value, kpi: &Value| {
            linked(&[
                ("creator/publications/week-one.yaml", issue),
                ("creator/outlets/course-letter.yaml", &outlet),
                ("brand/uses/course-letter.yaml", &grant),
                ("entity/company.yaml", &company),
                ("entity/company-other.yaml", &other),
                ("metrics/kpis/mail.yaml", kpi),
            ])
        };
        check(&issue, &kpi).unwrap();
        issue["measurements"][0]["definition"] = "metrics/kpis/mail".into();
        check(&issue, &kpi).unwrap();
        issue["measurements"][0]["definition"] = kpi["id"].clone();
        check(&issue, &kpi).unwrap();
        for (field, value, reason) in [
            ("entity", "entity/other", "another entity"),
            ("unit", "count", "exactly"),
            ("effective_from", "2026-06-03", "effective dates"),
            ("effective_to", "2026-06-02", "effective dates"),
        ] {
            let mut bad = kpi.clone();
            bad[field] = value.into();
            assert!(check(&issue, &bad).unwrap_err().contains(reason));
        }
    }

    #[test]
    fn impact_metric_families_differ_from_exact_kpi_units() {
        let mut obs = example("fieldwork", IMPACT);
        let company = example("fieldwork", "entity/company");
        let metric = example("fieldwork", "metrics/definitions/planted-area");
        let mut kpi = json!({
            "id":"metrics/kpis/land","entity":"entity/fieldwork","unit":"area",
            "effective_from":"2026-01-01"
        });
        let check = |obs: &Value, kpi: &Value| {
            linked(&[
                ("sustainability/observations/planted-area.yaml", obs),
                ("entity/company.yaml", &company),
                ("metrics/definitions/planted-area.yaml", &metric),
                ("metrics/kpis/land.yaml", kpi),
            ])
        };
        check(&obs, &kpi).unwrap();
        obs["metric"] = metric["id"].clone();
        check(&obs, &kpi).unwrap();
        obs["metric"] = kpi["id"].clone();
        assert!(check(&obs, &kpi).unwrap_err().contains("exactly"));
        kpi["unit"] = "acre".into();
        check(&obs, &kpi).unwrap();
        kpi["effective_to"] = "2026-03-30".into();
        assert!(check(&obs, &kpi).unwrap_err().contains("effective dates"));
        kpi["id"] = metric["id"].clone();
        obs["metric"] = metric["id"].clone();
        assert!(check(&obs, &kpi).unwrap_err().contains("unambiguous"));
    }

    #[test]
    fn both_aggregate_types_require_compatible_definitions_and_cannot_prove_calculations() {
        let mut obs = example(
            "fieldwork",
            "sustainability/observations/volunteer-hours-07",
        );
        let mut issue = example("creator-acme", "creator/publications/trial-cohorts");
        let outlet = example("creator-acme", "creator/outlets/main-video");
        let mut metric = example("creator-acme", "metrics/definitions/video-views");
        let check = |metric: &Value, issue: &Value, obs: &Value| {
            let common = ("metrics/definitions/views.yaml", metric);
            let publication = linked(&[
                ("creator/publications/trial-cohorts.yaml", issue),
                ("creator/outlets/main-video.yaml", &outlet),
                common,
            ]);
            let impact = linked(&[
                ("sustainability/observations/volunteer-hours-07.yaml", obs),
                common,
            ]);
            (publication, impact)
        };
        obs["metric"] = metric["id"].clone();
        let (publication, impact) = check(&metric, &issue, &obs);
        publication.unwrap();
        assert!(impact.unwrap_err().contains("unit"));
        metric["unit"] = "hours".into();
        let (publication, impact) = check(&metric, &issue, &obs);
        assert!(publication.unwrap_err().contains("unit"));
        impact.unwrap();
        metric["unit"] = "percentage".into();
        metric["calculation"] = "survey_response_rate".into();
        issue["measurements"][0]["value"]["unit"] = "percentage".into();
        obs["value"]["unit"] = "percentage".into();
        let (publication, impact) = check(&metric, &issue, &obs);
        for result in [publication, impact] {
            assert!(result.unwrap_err().contains("typed evidence"));
        }
        issue["measurements"][0]["definition"] = outlet["id"].clone();
        obs["metric"] = "metrics/definitions/missing".into();
        let (publication, impact) = check(&metric, &issue, &obs);
        assert!(publication.unwrap_err().contains("metric or KPI"));
        assert!(impact.unwrap_err().contains("unambiguous"));
    }

    #[test]
    fn definitions_resolve_by_entity_context_language_and_date() {
        let mut a = example("acme", TERM);
        let mut b = a.clone();
        b["id"] = "knowledge/terms/arr".into();
        b["term"] = "arr".into();
        b["aliases"] = json!([]);
        b["effective_from"] = "2026-08-01".into();
        fails(&[&a, &b], "overlaps");
        a["retired_on"] = "2026-08-01".into();
        passes(&[&a, &b]);
        a["retired_on"] = "2026-08-02".into();
        fails(&[&a, &b], "overlaps");
        b["context"] = "Freight".into();
        passes(&[&a, &b]);
        a["aliases"] = json!(["ARR", "arr"]);
        fails(&[&a], "overlaps");
    }

    #[test]
    fn retention_requires_visible_identifiers_evidence_and_hold_reasons() {
        let mut a = example("swim", ACTION);
        let s = example("swim", SCHEDULE);
        let c = example("swim", CONSENT);
        a["holds"] = json!([{
            "placed_on":"2027-04-08","evidence":"evidence/holds/start",
            "reason":"Review acknowledgement.\n\nAwait operator’s response.",
            "released_on":"2027-04-13","release_evidence":"evidence/holds/end"
        }]);
        a["completion"] = json!({"completed_on":"2027-04-14","disposition":"secure_wipe",
            "performed_by":"people/team/ella-reed","evidence":"evidence/logs/done"});
        passes(&[&a, &s, &c]);
        for (path, message) in [
            ("/batch", "visible batch"),
            ("/holds/0/reason", "visible reason"),
            ("/holds/0/evidence", "visible hold evidence"),
            ("/holds/0/release_evidence", "visible hold evidence"),
            ("/completion/evidence", "visible completion evidence"),
        ] {
            let mut hidden = a.clone();
            *hidden.pointer_mut(path).unwrap() = " \n\u{200b}\u{2800}\u{0301} ".into();
            fails(&[&hidden, &s, &c], message);
        }
        a["batch"] = "receipt-\u{200b}042".into();
        fails(&[&a, &s, &c], "visible batch");
    }

    #[test]
    fn retention_traces_controller_policy_asset_trigger_and_disposition() {
        let mut a = example("swim", ACTION);
        let mut s = example("swim", SCHEDULE);
        let mut c = example("swim", CONSENT);
        passes(&[&a, &s, &c]);
        c["state"] = "granted".into();
        fails(&[&a, &s, &c], "consent state");
        c["state"] = "withdrawn".into();
        c["withdrawn_at"] = "2026-04-09".into();
        fails(&[&a, &s, &c], "linked withdrawal");
        c["withdrawn_at"] = "2026-04-10".into();
        c["controller"] = "entity/other".into();
        fails(&[&a, &s, &c], "another entity");
        c["controller"] = "entity/company".into();
        s["covers_assets"] = json!(["operations/assets/different"]);
        fails(&[&a, &s, &c], "asset is outside");
        s = example("swim", SCHEDULE);
        a["triggered_on"] = "2028-01-31".into();
        s["trigger"] = "creation".into();
        s["retention_months"] = 1.into();
        fails(&[&a, &s], "calendar months");
        a["due_on"] = "2028-02-29".into();
        passes(&[&a, &s]);
        a["completion"] = json!({"completed_on":"2028-02-28","disposition":"secure_wipe",
            "performed_by":"people/team/ella-reed","evidence":"evidence/logs/done"});
        fails(&[&a, &s], "predates");
        a["completion"]["completed_on"] = "2028-03-10".into();
        a["completion"]["disposition"] = "transfer_out".into();
        fails(&[&a, &s], "disposition differs");
        a["completion"]["disposition"] = "secure_wipe".into();
        a["holds"] =
            json!([{"placed_on":"2028-02-27","evidence":"evidence/holds/start","reason":"Audit"}]);
        fails(&[&a, &s], "every hold");
        a["holds"][0]["released_on"] = "2028-03-11".into();
        fails(&[&a, &s], "release needs");
        a["holds"][0]["release_evidence"] = "evidence/holds/end".into();
        fails(&[&a, &s], "every hold");
        a["holds"][0]["released_on"] = "2028-03-10".into();
        passes(&[&a, &s]);
        let typed = RetentionAction::deserialize(&a).unwrap();
        assert!(typed.held_on(&typed.due_on));
        assert!(!typed.held_on(&typed.completion.as_ref().unwrap().completed_on));
        let mut duplicate = a.clone();
        duplicate["id"] = "privacy/retention-actions/copy".into();
        fails(&[&a, &s, &duplicate], "duplicate retention batch");
        s["supports_legal_hold"] = false.into();
        fails(&[&a, &s], "support holds");
    }

    #[test]
    fn measured_impact_compares_scaled_quantities_without_claiming_assurance() {
        let mut obs = example("fieldwork", IMPACT);
        let disclosure = example("fieldwork", "sustainability/disclosures/marsh-review");
        let met = |value: &Value| ImpactObservation::deserialize(value).unwrap().target_met();
        assert_eq!(met(&obs), Some(true));
        obs["value"]["units"] = 59.into();
        assert_eq!(met(&obs), Some(false));
        obs["target"]["direction"] = "at_most".into();
        assert_eq!(met(&obs), Some(true));
        obs["target"]["value"]["unit"] = "hectare".into();
        assert_eq!(met(&obs), None);
        fails(&[&obs, &disclosure], "observed unit");
        obs["target"]["value"]["unit"] = "acre".into();
        obs["period_end"] = "2026-04-01".into();
        fails(&[&obs, &disclosure], "disclosure period");
        obs["period_end"] = "2026-03-31".into();
        let mut prior = obs.clone();
        prior["id"] = "sustainability/observations/prior".into();
        prior["period_start"] = "2025-01-01".into();
        prior["disclosure"] = Value::Null;
        obs["baseline"] = prior["id"].clone();
        fails(&[&obs, &prior, &disclosure], "baseline must end");
        prior["period_end"] = "2025-03-31".into();
        passes(&[&obs, &prior, &disclosure]);
        prior["boundary"] = "Other region".into();
        fails(&[&obs, &prior, &disclosure], "same boundary");
    }

    #[test]
    fn typed_decode_errors_do_not_suppress_domain_checks() {
        let mut inventory = example("fieldwork", "sustainability/emissions/2026-q1");
        inventory["base_year"] = json!(2026.0);
        inventory["lines"][0]["tco2e"] = json!(720);
        fails(&[&inventory], "cannot decode typed emissions-inventory");
        let mut schedule = example("swim", SCHEDULE);
        let mut action = example("swim", ACTION);
        action["due_on"] = action["triggered_on"].clone();
        for value in [json!(12.0), json!(-1.0), json!(2_147_483_648u64)] {
            schedule["retention_months"] = value;
            fails(
                &[&schedule, &action],
                "cannot decode typed retention-schedule",
            );
            fails(&[&schedule, &action], "readable retention schedule");
        }
        fails(&[&action], "readable retention schedule");
        let issue = example("creator-acme", RELEASE);
        fails(&[&issue], "readable publication outlet");
        fails(
            &[&issue, &example("creator-acme", OUTLET)],
            "unreadable brand use",
        );
    }

    #[test]
    fn emissions_require_consistent_factors_scope_and_method() {
        let mut inventory = example("fieldwork", "sustainability/emissions/2026-q1");
        passes(&[&inventory]);
        inventory["lines"][0]["tco2e"] = 720.into();
        fails(&[&inventory], "emission_factor");
        inventory["lines"][0]["tco2e"] = 0.72.into();
        inventory["lines"][1]["scope2_method"] = Value::Null;
        fails(&[&inventory], "method");
        inventory["lines"][1]["scope2_method"] = "location_based".into();
        inventory["lines"][0]["scope3_category"] = "business_travel".into();
        fails(&[&inventory], "category");
        inventory["lines"][0]["scope3_category"] = Value::Null;
        inventory["lines"][0]["activity_quantity"] = json!(-300);
        inventory["lines"][0]["emission_factor_kg_co2e"] = json!(-2.4);
        fails(&[&inventory], "nonnegative");
    }
}
