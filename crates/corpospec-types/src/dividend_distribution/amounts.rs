//! Fixed-scale arithmetic over decoded legacy numeric fields.
//! Sub-unit remainders must be resolved at source before declaring a payout.
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::fmt;

const SCALE: u128 = 1_000_000_000;

/// Nonnegative quantity or money in a single distribution. Never sum
/// amounts from different distributions without first checking their units.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Amount(u128);

impl Amount {
    /// Read a decimal that can be represented exactly at up to nine places.
    /// Keep inputs within the integer range shared with numeric clients.
    pub fn read(value: &Value) -> Option<Self> {
        let n = value.as_number()?;
        let raw = n.to_string();
        if matches!(raw.as_str(), "-0" | "-0.0") {
            return Some(Self::default());
        }
        let (digits, exp) = match raw.split_once(['e', 'E']) {
            Some((d, e)) => (d, e.parse::<i32>().ok()?),
            None => (raw.as_str(), 0),
        };
        let (whole, frac) = digits.split_once('.').unwrap_or((digits, ""));
        let coefficient = format!("{whole}{frac}").parse::<u128>().ok()?;
        let shift = exp
            .checked_add(9)?
            .checked_sub(i32::try_from(frac.len()).ok()?)?;
        let factor = 10_u128.checked_pow(shift.unsigned_abs())?;
        let scaled = if shift >= 0 {
            coefficient.checked_mul(factor)?
        } else if coefficient.is_multiple_of(factor) {
            coefficient / factor
        } else {
            return None;
        };
        (scaled <= 9_007_199_254_740_991 * SCALE).then_some(Self(scaled))
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    fn extends(self, rate: Self, gross: Self) -> bool {
        self.0
            .checked_mul(rate.0)
            .is_some_and(|p| gross.0.checked_mul(SCALE) == Some(p))
    }

    pub fn positive(self) -> bool {
        self.0 > 0
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0 / SCALE)?;
        let remainder = self.0 % SCALE;
        if remainder != 0 {
            write!(out, ".{}", format!("{remainder:09}").trim_end_matches('0'))?;
        }
        Ok(())
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// One allocation, or the reconciled sum across recipients.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Allocation {
    pub units: Amount,
    pub gross: Amount,
    pub withholding: Amount,
    pub net: Amount,
}

impl Allocation {
    fn add(self, other: Self) -> Option<Self> {
        Some(Self {
            units: self.units.checked_add(other.units)?,
            gross: self.gross.checked_add(other.gross)?,
            withholding: self.withholding.checked_add(other.withholding)?,
            net: self.net.checked_add(other.net)?,
        })
    }
}

/// Arithmetic projection from the original decoded record. No party names,
/// approval claims or payment assertions are part of this calculation.
#[derive(Debug)]
pub struct Breakdown {
    pub per_unit: Amount,
    pub total: Allocation,
    pub lines: Vec<Allocation>,
}

impl Breakdown {
    /// Use the original decoded decimal fields for validation, before conversion
    /// into a typed record which may have lost precision at input.
    pub fn reconcile(v: &Value) -> Result<Self, &'static str> {
        let read = |field: &Value| {
            Amount::read(field)
                .ok_or("use nonnegative distribution amounts with at most nine decimal places")
        };
        let per_unit = read(&v["per_unit_amount"])?;
        let rows = v["lines"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("list at least one recipient")?;
        let mut total = Allocation::default();
        let mut lines = Vec::with_capacity(rows.len());
        for row in rows {
            let item = Allocation {
                units: read(&row["units_held"])?,
                gross: read(&row["gross_amount"])?,
                withholding: read(&row["withholding_tax"])?,
                net: read(&row["net_amount"])?,
            };
            if !item.units.positive()
                || !per_unit.positive()
                || !item.units.extends(per_unit, item.gross)
            {
                return Err(
                    "each gross amount must equal positive units times the positive distribution rate",
                );
            }
            if item.net.checked_add(item.withholding) != Some(item.gross) {
                return Err(
                    "each net amount plus withholding must equal the recipient's gross amount",
                );
            }
            total = total
                .add(item)
                .ok_or("distribution totals exceed the supported precision")?;
            lines.push(item);
        }
        if read(&v["total_gross"])? != total.gross
            || read(&v["total_withholding"])? != total.withholding
            || read(&v["total_net"])? != total.net
        {
            return Err("sum all recipient gross, withholding and net amounts exactly");
        }
        Ok(Self {
            per_unit,
            total,
            lines,
        })
    }
}
