use super::{Record, day};
use crate::{
    ValidationError, ValidationResult, layers::commerce::decimal, refs::validate_path_ref_shape,
};
use chrono::{DateTime, NaiveDate, Timelike, Utc};
use corpospec_types::service_series::{SeriesBooking, SeriesLimits, ServiceSeries};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Checked<T> = Result<T, &'static str>;
type Moment = DateTime<Utc>;
type Interval = (Moment, Moment);
type Reservation<'a> = (NaiveDate, bool, Interval, &'a str);

fn require(condition: bool, why: &'static str) -> Checked<()> {
    if condition { Ok(()) } else { Err(why) }
}

fn local(key: &str) -> bool {
    key.len() <= 1024 && !key.contains(':') && validate_path_ref_shape(key).is_ok()
}

pub(super) fn instant(raw: &str) -> Checked<Moment> {
    // Require a known UTC offset and avoid silently rounding sub-nanosecond
    // values or treating leap seconds as ordinary calendar seconds.
    let parsed = DateTime::parse_from_rfc3339(raw)
        .map_err(|_| "supply RFC 3339 session times with offsets")?;
    let fraction = raw
        .split_once('.')
        .map_or(0, |(_, s)| s.bytes().take_while(u8::is_ascii_digit).count());
    require(
        !raw.ends_with("-00:00") && fraction <= 9 && parsed.nanosecond() < 1_000_000_000,
        "expected a known offset and whole or fractional seconds up to nanoseconds",
    )?;
    Ok(parsed.with_timezone(&Utc))
}

fn field<'a>(v: &'a Value, k: &str) -> Checked<&'a str> {
    v[k].as_str()
        .ok_or("linked source lacks required identity, date or field")
}

fn identity(doc: &Value) -> Checked<&str> {
    let id = field(doc, "id")?;
    require(local(id), "expected a local source identity")?;
    Ok(id)
}

pub(super) struct Ledger<'a> {
    aliases: BTreeMap<&'a str, Option<Record<'a>>>,
    lines: BTreeSet<(&'a str, u32)>,
    executions: BTreeSet<&'a str>,
    evidence: BTreeSet<String>,
    calendar: BTreeMap<&'a str, Vec<Reservation<'a>>>,
}

impl<'a> Ledger<'a> {
    pub(super) fn new(records: &[Record<'a>]) -> Self {
        let mut aliases = BTreeMap::new();
        for r in records {
            let path = r
                .path
                .strip_suffix(".yaml")
                .or_else(|| r.path.strip_suffix(".md"));
            let id = r.value["id"].as_str().filter(|&key| Some(key) != path);
            for key in path.into_iter().chain(id) {
                aliases
                    .entry(key)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(*r));
            }
        }
        Self {
            aliases,
            lines: BTreeSet::new(),
            executions: BTreeSet::new(),
            evidence: BTreeSet::new(),
            calendar: BTreeMap::new(),
        }
    }

    fn get(&self, key: &str, slug: &str) -> Checked<&'a Value> {
        let target = self
            .aliases
            .get(key)
            .copied()
            .flatten()
            .filter(|r| r.slug == slug && local(key))
            .ok_or("expected an unambiguous local reference of the declared type")?;
        let id = identity(target.value)?;
        require(
            self.aliases
                .get(id)
                .copied()
                .flatten()
                .is_some_and(|r| r.path == target.path),
            "canonical source ID is ambiguous",
        )?;
        Ok(target.value)
    }

    fn link(&self, doc: &Value, key: &str, slug: &str) -> Checked<&'a str> {
        identity(self.get(field(doc, key)?, slug)?)
    }

    pub(super) fn entity(&self, key: &str) -> Checked<&'a str> {
        identity(self.get(key, "entity")?)
    }

    fn owned(&self, key: &str, slug: &str, entity: &str) -> Checked<&'a Value> {
        let doc = self.get(key, slug)?;
        require(
            self.link(doc, "entity", "entity")? == entity,
            "linked record belongs to a different entity",
        )?;
        Ok(doc)
    }

    fn limits(&self, limits: &SeriesLimits, s: &ServiceSeries, owner: &str) -> Checked<()> {
        let plan = self.owned(&limits.plan.0, "pricing-plan", owner)?;
        let booked = day(&s.booked_on.0)?;
        require(
            plan["status"] != "draft"
                && day(field(plan, "effective_from")?)? <= booked
                && plan["effective_to"]
                    .as_str()
                    .map(day)
                    .transpose()?
                    .is_none_or(|d| booked <= d),
            "select a plan in force on the booking date",
        )?;
        require(
            super::super::stock::visible_label(&limits.capacity_dimension)
                && super::super::stock::visible_label(&limits.sessions_dimension)
                && limits.capacity_dimension != limits.sessions_dimension,
            "select distinct capacity and visit dimensions",
        )?;
        for (dimension, expected) in [
            (&limits.capacity_dimension, s.capacity),
            (&limits.sessions_dimension, s.sessions_per_place),
        ] {
            let mut rows = plan["usage_limits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["dimension"].as_str() == Some(dimension));
            require(
                rows.next().and_then(|row| decimal(&row["hard_limit"], 1))
                    == Some(i128::from(expected))
                    && rows.next().is_none(),
                "map capacity and visits to unique matching hard limits",
            )?;
        }
        Ok(())
    }

    fn booking(
        &mut self,
        booking: &SeriesBooking,
        series: &ServiceSeries,
        entity: &str,
        product: &str,
    ) -> Checked<u32> {
        let customer = identity(self.get(&booking.customer.0, "customer")?)?;
        let invoice = self.owned(&booking.invoice.0, "invoice-issued", entity)?;
        require(
            self.link(invoice, "customer", "customer")? == customer,
            "booking customer disagrees with invoice",
        )?;
        // A signed credit can have ordinary issued status. Check only the sign
        // here: free places are valid and no payment evidence is implied.
        let nonnegative = |v: &Value| v.as_f64().is_some_and(|n| n >= 0.0);
        require(
            matches!(
                invoice["status"].as_str(),
                Some("issued" | "partially_paid" | "paid" | "overdue" | "written_off")
            ) && nonnegative(&invoice["total_net"])
                && nonnegative(&invoice["total_gross"])
                && day(field(invoice, "issued_at")?)? <= day(&series.booked_on.0)?,
            "booking needs an issued non-credit invoice by the booking date",
        )?;
        let key = identity(invoice)?;
        require(
            self.lines.insert((key, booking.line)),
            "an invoice line cannot fund multiple bookings",
        )?;
        let position = booking
            .line
            .checked_sub(1)
            .ok_or("expected a one-based invoice line number")? as usize;
        let line = invoice["lines"]
            .get(position)
            .ok_or("expected a one-based invoice line number")?;
        require(
            nonnegative(&line["unit_price"]) && nonnegative(&line["total_net"]),
            "a credit line cannot back a service booking",
        )?;
        require(
            self.link(line, "product", "product")? == product,
            "invoice line identifies a different product",
        )?;
        let places = decimal(&line["quantity"], 1)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0)
            .ok_or("invoice quantity must be a positive whole number of places")?;
        if let Some(execution) = &booking.execution {
            let fulfillment = self.owned(&execution.0, "execution", entity)?;
            let order = self.owned(field(fulfillment, "order")?, "trade-order", entity)?;
            let item = self.owned(field(fulfillment, "item")?, "item-revision", entity)?;
            let accepted = &fulfillment["accepted"];
            let scale = accepted["scale"]
                .as_u64()
                .filter(|n| *n <= 9)
                .ok_or("invalid execution quantity scale")?;
            require(
                fulfillment["kind"] == "deliver"
                    && order["side"] == "sell"
                    && self.link(order, "invoice", "invoice-issued")? == key
                    && self.link(order, "party", "customer")? == customer
                    && self.link(item, "product", "product")? == product
                    && item["kind"] == "service"
                    && accepted["unit"] == item["unit"]
                    && accepted["units"].as_i64().map(i128::from)
                        == Some(i128::from(places) * 10i128.pow(scale as u32))
                    && self.link(fulfillment, "location", "location")?
                        == self.link_location(series)?
                    && self.executions.insert(identity(fulfillment)?),
                "link a distinct matching service delivery for the invoiced places",
            )?;
            // Commerce matches invoice and order lines by position. Quantity
            // and product alone cannot distinguish otherwise identical lines.
            require(
                field(&order["lines"][position], "line")? == field(fulfillment, "line")?,
                "the execution must deliver the same order line as the booking",
            )?;
        }
        Ok(places)
    }

    fn link_location(&self, s: &ServiceSeries) -> Checked<&'a str> {
        identity(self.get(&s.location.0, "location")?)
    }

    fn reserve(
        &mut self,
        resource: &'a str,
        scheduled: NaiveDate,
        release: Option<NaiveDate>,
        slot: Interval,
        path: &'a str,
    ) {
        if release == Some(scheduled) {
            return;
        }
        let calendar = self.calendar.entry(resource).or_default();
        calendar.push((scheduled, true, slot, path));
        if let Some(end) = release {
            calendar.push((end, false, slot, path));
        }
    }

    // Each cancellation releases its slot before new bookings on the same
    // calendar day. A later cancellation cannot cure an earlier double booking.
    pub(super) fn check_calendars(mut self) -> ValidationResult<()> {
        for events in self.calendar.values_mut() {
            events.sort_unstable();
            let mut active = BTreeMap::new();
            for &(day, add, (start, end), path) in events.iter() {
                if !add {
                    active.remove(&start);
                    continue;
                }
                if let Some((_, &(until, prior))) = active.range(..end).next_back()
                    && until > start
                {
                    return Err(ValidationError::msg(format!(
                        "{path}: exclusive operator or location overlaps {prior} on the schedule as of {day}."
                    )));
                }
                active.insert(start, (end, path));
            }
        }
        Ok(())
    }

    pub(super) fn check(&mut self, path: &'a str, s: &ServiceSeries) -> Checked<(&'a str, u64)> {
        require(
            path.strip_suffix(".yaml") == Some(&s.id.0),
            "the service series ID must match its file",
        )?;
        self.get(&s.id.0, "service-series")?;
        let owner = self.entity(&s.entity.0)?;
        let product = identity(self.get(&s.product.0, "product")?)?;
        let resource = identity(self.owned(&s.location.0, "location", owner)?)?;
        let booked = day(&s.booked_on.0)?;
        require(
            !s.bookings.is_empty() && s.capacity > 0 && s.sessions_per_place > 0,
            "supply bookings, positive capacity and a positive visit allowance",
        )?;
        if let Some(limits) = &s.limits {
            self.limits(limits, s, owner)?;
        }
        let mut places = 0u32;
        for b in &s.bookings {
            places = places
                .checked_add(self.booking(b, s, owner, product)?)
                .filter(|n| *n <= s.capacity)
                .ok_or("booked places exceed capacity")?;
        }
        let mut keys = BTreeSet::new();
        let mut cancelled = BTreeMap::new();
        let mut redemptions = Vec::new();
        let mut originals = 0usize;
        let mut delivered = 0usize;
        let mut first = NaiveDate::MAX;
        let mut last = NaiveDate::MIN;
        for session in &s.sessions {
            let scheduled = day(&session.scheduled_on.0)?;
            let start = instant(&session.starts_at)?;
            let end = instant(&session.ends_at)?;
            require(
                booked <= scheduled && scheduled <= start.date_naive() && start < end,
                "book, schedule and deliver in order with a positive interval",
            )?;
            require(
                session.key > 0 && keys.insert(session.key),
                "session keys must be positive and distinct",
            )?;
            if let Some(prior) = session.replaces {
                require(
                    prior < session.key,
                    "a replacement must have a higher key than its predecessor",
                )?;
                redemptions.push((prior, scheduled));
            } else {
                originals += 1;
            }
            let operator = self.get(&session.operator.0, "person")?;
            let person = identity(operator)?;
            if !operator["employer"].is_null() {
                require(
                    self.link(operator, "employer", "entity")? == owner,
                    "in-house operator must belong to this entity",
                )?;
                if session.cancellation.is_none() {
                    // A half-open interval ending exactly at midnight does not
                    // require the operator to be employed the following day.
                    let last_worked = (end - chrono::Duration::nanoseconds(1)).date_naive();
                    require(
                        operator["start_date"]
                            .as_str()
                            .map(day)
                            .transpose()?
                            .is_none_or(|d| d <= start.date_naive())
                            && operator["end_date"]
                                .as_str()
                                .map(day)
                                .transpose()?
                                .is_none_or(|d| d >= last_worked),
                        "session outside recorded operator service dates",
                    )?;
                }
            }
            let mut release = None;
            if let Some(c) = &session.cancellation {
                let date = day(&c.cancelled_on.0)?;
                require(
                    session.delivery.is_none()
                        && date >= scheduled
                        && date <= end.date_naive()
                        && local(&c.evidence.0),
                    "cancellation needs dated evidence within the booking window and excludes delivery",
                )?;
                if let Some(r) = &c.incident {
                    let incident = self.owned(&r.0, "incident", owner)?;
                    let detected = field(incident, "detected_at")?;
                    let detected = if detected.len() == 10 {
                        day(detected)?
                    } else {
                        instant(detected)?.date_naive()
                    };
                    require(
                        detected <= date,
                        "an incident cannot justify an earlier cancellation",
                    )?;
                }
                cancelled.insert(session.key, date);
                release = Some(date);
            }
            if let Some(d) = &session.delivery {
                require(
                    day(&d.recorded_on.0)? >= end.date_naive()
                        && local(&d.evidence.0)
                        && self.evidence.insert(d.evidence.0.clone()),
                    "each delivery needs its own register evidence dated on or after session end",
                )?;
                let mut register = BTreeSet::new();
                require(
                    d.register.len() == places as usize
                        && d.register
                            .iter()
                            .all(|n| *n > 0 && *n <= places && register.insert(*n)),
                    "register must contain each booked place exactly once",
                )?;
                require(d.attended <= places, "attendance exceeds booked places")?;
                delivered += 1;
                first = first.min(start.date_naive());
                last = last.max(end.date_naive());
            }
            self.reserve(resource, scheduled, release, (start, end), path);
            self.reserve(person, scheduled, release, (start, end), path);
        }
        require(
            originals <= s.sessions_per_place as usize,
            "more original sessions than promised visits",
        )?;
        for (key, scheduled) in redemptions {
            require(
                cancelled.remove(&key).is_some_and(|d| d <= scheduled),
                "replace a cancelled session only once and only after cancellation",
            )?;
        }
        for b in &s.bookings {
            if let Some(execution) = &b.execution {
                let doc = self.get(&execution.0, "execution")?;
                let start = day(field(doc, "started_on")?)?;
                let end = day(field(doc, "completed_on")?)?;
                require(
                    delivered == s.sessions_per_place as usize && start <= first && last <= end,
                    "an aggregate delivery must cover all completed visits",
                )?;
            }
        }
        Ok((owner, u64::from(places)))
    }
}
