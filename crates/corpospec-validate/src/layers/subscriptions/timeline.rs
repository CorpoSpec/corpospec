//! Replay by effective date using only decisions already recorded at the
//! chosen knowledge date. A missing renewal expires access automatically.
use super::{Check, Keys, date, need, target};
use chrono::{Months, NaiveDate};
use corpospec_types::subscription::{
    RateBasis, Subscription, SubscriptionAction as Action, SubscriptionTerms,
};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Trial,
    Active,
    Paused,
    Expired,
    Cancelled,
    Terminated,
}

#[derive(Clone, Copy)]
pub(super) struct Segment<'a> {
    pub start: NaiveDate,
    // Exclusive and limited by the following effective event.
    pub stop: NaiveDate,
    pub terms: &'a SubscriptionTerms,
    pub recorded: NaiveDate,
    pub months: u32,
}

pub(super) struct History<'a> {
    pub state: Option<State>,
    pub active: Vec<Segment<'a>>,
    pub through: Option<NaiveDate>,
    pub events: usize,
}

fn price(
    keys: &Keys<'_>,
    account: &Subscription,
    terms: &SubscriptionTerms,
    effective: NaiveDate,
) -> Check<u32> {
    let plan = target(keys, &terms.plan.0, "pricing-plan")?;
    need(
        target(keys, super::text(plan, "entity")?, "entity")?["id"] == account.entity.0,
        "the plan must belong to the subscription entity",
    )?;
    let months = match plan["billing_period"].as_str() {
        Some("monthly") => 1,
        Some("quarterly") => 3,
        Some("annual") => 12,
        Some("biennial") => 24,
        Some("triennial") => 36,
        _ => return Err("select a recurring billing interval"),
    };
    need(
        plan["status"] != "draft"
            && date(super::text(plan, "effective_from")?)? <= effective
            && (plan["effective_to"].is_null()
                || effective <= date(super::text(plan, "effective_to")?)?),
        "the selected plan is unavailable when these terms start",
    )?;
    let price = &terms.unit_price;
    need(
        terms.units > 0
            && price.scale <= 9
            && price.minor > 0
            && price.minor <= corpospec_types::foundation::MAX_EXACT
            && plan["currency"] == price.currency.0,
        "supply positive units and a positive price in the plan currency",
    )?;
    need(
        plan["pricing_dimension"] != "flat" || terms.units == 1,
        "a flat subscription has exactly one unit",
    )?;
    if terms.basis == RateBasis::List {
        need(
            (plan["pricing_dimension"] == "flat" && terms.units == 1)
                || plan["pricing_dimension"] == "per_seat",
            "use a flat or per-seat price for list commitments",
        )?;
        need(
            super::super::commerce::decimal(
                &plan["base_price_per_period"],
                10_i128.pow(price.scale.into()),
            ) == Some(price.minor.into()),
            "the rate differs from the stated list price",
        )?;
    }
    Ok(months)
}

impl<'a> History<'a> {
    pub(super) fn replay(
        keys: &Keys<'_>,
        sub: &'a Subscription,
        as_of: NaiveDate,
        known_on: NaiveDate,
    ) -> Check<Self> {
        use State::*;
        let mut history = Self {
            state: None,
            active: Vec::new(),
            through: None,
            events: 0,
        };
        let mut retained = None;
        let mut previous = None;
        for event in &sub.events {
            let when = date(&event.effective_on.0)?;
            let recorded = date(&event.recorded_on.0)?;
            if when > as_of || recorded > known_on {
                continue;
            }
            // Only a renewal followed by an immediate pause shares a
            // boundary. It creates no paid service days on the pause date.
            need(
                previous.is_none_or(|(last, action)| {
                    last < when
                        || (last == when
                            && action == Action::Renew
                            && event.action == Action::Pause)
                }),
                "order changes by effective date and avoid conflicting same-day changes",
            )?;
            previous = Some((when, event.action));
            history.events += 1;
            let prior = history.state;
            if let Some(until) = history.through {
                need(
                    when <= until,
                    "an expired subscription requires a new agreement",
                )?;
                if when == until {
                    need(
                        matches!(
                            event.action,
                            Action::Renew | Action::Cancel | Action::Terminate
                        ) || (prior == Some(Trial) && event.action == Action::Activate),
                        "renew or close the agreement at its expiry",
                    )?;
                }
            }
            if prior == Some(Active)
                && let Some(s) = history.active.last_mut()
            {
                s.stop = when;
            }
            need(
                event.terms.is_some()
                    == matches!(
                        event.action,
                        Action::Activate | Action::Renew | Action::Amend
                    )
                    && event.trial_until.is_some() == (event.action == Action::Trial),
                "provide exactly the terms or trial boundary required by the change",
            )?;
            let next = match (event.action, prior) {
                (Action::Trial, None) => {
                    let end = date(&event.trial_until.as_ref().ok_or("missing trial end")?.0)?;
                    need(end > when, "a trial must have a positive duration")?;
                    history.through = Some(end);
                    Trial
                }
                (Action::Activate, None | Some(Trial)) => Active,
                (Action::Amend, Some(Active)) => Active,
                (Action::Renew, Some(Active | Paused)) => {
                    need(
                        history.through == Some(when),
                        "the renewal must start at the prior boundary",
                    )?;
                    Active
                }
                (Action::Pause, Some(Active)) => Paused,
                (Action::Resume, Some(Paused)) => Active,
                (Action::Cancel, Some(Trial | Active | Paused)) => Cancelled,
                (Action::Terminate, Some(Trial | Active | Paused)) => Terminated,
                _ => return Err("invalid subscription transition or missing earlier decision"),
            };
            if let Some(terms) = &event.terms {
                let months = price(keys, sub, terms, when)?;
                let end = date(&terms.renew_on.0)?;
                need(
                    end > when,
                    "the renewal boundary must follow the start of the terms",
                )?;
                history.through = Some(end);
                retained = Some((terms, months));
            }
            if next == Active {
                let (terms, months) = retained.ok_or("active service needs terms")?;
                let stop = history
                    .through
                    .ok_or("active service needs a renewal boundary")?;
                history.active.push(Segment {
                    start: when,
                    stop,
                    terms,
                    months,
                    recorded,
                });
            } else if matches!(next, Cancelled | Terminated) {
                history.through = None;
            }
            history.state = Some(next);
        }
        if history.through.is_some_and(|end| end <= as_of) {
            history.state = Some(Expired);
        }
        Ok(history)
    }
}

impl Segment<'_> {
    pub(super) fn covers_cycle(&self, start: NaiveDate, end: NaiveDate) -> bool {
        use chrono::Datelike;
        // Calendar anniversaries always use the original anchor. A January
        // 31 start yields February 28/29 then March 31, without drift.
        let distance = (start.year() - self.start.year()) * 12 + start.month() as i32
            - self.start.month() as i32;
        let Ok(n) = u32::try_from(distance) else {
            return false;
        };
        n.is_multiple_of(self.months)
            && self.start.checked_add_months(Months::new(n)) == Some(start)
            && self
                .start
                .checked_add_months(Months::new(n + self.months))
                .is_some_and(|next| next.pred_opt() == Some(end))
    }
}
