//! Exact arithmetic for measured amounts. Every stored fraction is reduced,
//! with an i128 numerator and a positive i128 denominator. Unsigned
//! intermediate magnitudes also support the absolute value of i128::MIN.
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{cmp::Ordering, collections::BTreeMap};

const RANGE: &str = "Exact measurement exceeds the arithmetic range.";
const DIMENSIONS: &str = "Use matching units or supply an explicit conversion.";
const MAX_FACTORS: usize = 16;
const MAX_LABEL: usize = 256;

/// Products on either side of one slash. For example, USD/kg*day denotes
/// USD per kg per day. Units are literal, including percentage and bps.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unit(BTreeMap<String, i8>);

impl Unit {
    fn parse(label: &str) -> Result<Self> {
        ensure!(label.len() <= MAX_LABEL, "Unit exceeds 256 bytes.");
        let (top, bottom) = label.split_once('/').unwrap_or((label, "1"));
        let mut powers = BTreeMap::<String, i8>::new();
        let mut count = 0;
        for (side, sign) in [(top, 1), (bottom, -1)] {
            if side == "1" {
                continue;
            }
            for token in side.split('*') {
                count += 1;
                ensure!(count <= MAX_FACTORS, "Use at most 16 unit factors.");
                ensure!(
                    token.len() <= 64
                        && token
                            .as_bytes()
                            .first()
                            .is_some_and(u8::is_ascii_alphabetic)
                        && token
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
                    "Use ASCII unit names of up to 64 characters, * for products, one / for ratios, or 1 for a scalar."
                );
                *powers.entry(token.to_owned()).or_default() += sign;
            }
        }
        powers.retain(|_, exponent| *exponent != 0);
        Ok(Self(powers))
    }

    fn product(&self, other: &Self, divide: bool) -> Result<Self> {
        let mut result = self.clone();
        for (token, &power) in &other.0 {
            // Each operand has at most 16 factors, so even before reducing
            // the result each signed exponent fits in [-32, 32].
            *result.0.entry(token.clone()).or_default() += if divide { -power } else { power };
        }
        result.0.retain(|_, p| *p != 0);
        let factors = result
            .0
            .values()
            .map(|p| usize::from(p.unsigned_abs()))
            .sum::<usize>();
        ensure!(
            factors <= MAX_FACTORS && result.label().len() <= MAX_LABEL,
            "Derived unit exceeds 16 factors or 256 bytes."
        );
        Ok(result)
    }

    fn label(&self) -> String {
        let (mut top, mut bottom) = (Vec::new(), Vec::new());
        for (name, &power) in &self.0 {
            let side = if power > 0 { &mut top } else { &mut bottom };
            side.extend(std::iter::repeat_n(
                name.as_str(),
                usize::from(power.unsigned_abs()),
            ));
        }
        if top.is_empty() {
            top.push("1");
        }
        let mut label = top.join("*");
        if !bottom.is_empty() {
            label.push('/');
            label.push_str(&bottom.join("*"));
        }
        label
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn scale(places: u8) -> Result<i128> {
    ensure!(places <= 9, "Use at most nine decimal places.");
    Ok(10_i128.pow(u32::from(places)))
}

/// One step of long division. Avoid remainder * 10 overflowing near
/// i128::MAX. Each partial sum is strictly below twice the denominator.
fn digit(remainder: &mut u128, denominator: u128) -> u8 {
    let mut next = 0;
    let mut n = 0;
    for _ in 0..10 {
        next += *remainder;
        if next >= denominator {
            next -= denominator;
            n += 1;
        }
    }
    *remainder = next;
    n
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Measure {
    n: i128,
    d: i128,
    unit: Unit,
}

impl Measure {
    fn reduced(negative: bool, n: u128, d: u128, unit: Unit) -> Result<Self> {
        ensure!(d != 0, "Cannot divide a measurement by zero.");
        let common = gcd(n, d);
        let magnitude = n / common;
        let n = if negative && magnitude == i128::MIN.unsigned_abs() {
            i128::MIN
        } else {
            let signed = i128::try_from(magnitude).context(RANGE)?;
            if negative { -signed } else { signed }
        };
        Ok(Self {
            n,
            d: i128::try_from(d / common).context(RANGE)?,
            unit,
        })
    }

    /// Interpret the canonical JSON spelling, never a binary float product.
    /// Legacy input has at most nine places and a safe normalized coefficient.
    pub(super) fn decimal(value: &Value, unit: &str) -> Result<Self> {
        const LIMIT: u128 = 9_007_199_254_740_991;
        let raw = value
            .as_number()
            .context("Expected a numeric measurement.")?
            .to_string();
        let (mantissa, exponent) = match raw.split_once(['e', 'E']) {
            Some((m, e)) => (m, e.parse::<i32>().context(RANGE)?),
            None => (raw.as_str(), 0),
        };
        let mut coefficient = mantissa.replace('.', "").parse::<i128>().context(RANGE)?;
        if coefficient == 0 {
            return Self::scaled(0, 0, unit);
        }
        let decimals = mantissa
            .split_once('.')
            .map_or(0, |(_, digits)| digits.len());
        let mut places = i32::try_from(decimals)
            .context(RANGE)?
            .checked_sub(exponent)
            .context(RANGE)?;
        while places > 0 && coefficient % 10 == 0 {
            coefficient /= 10;
            places -= 1;
        }
        if places < 0 {
            let multiplier = 10_i128.checked_pow(places.unsigned_abs()).context(RANGE)?;
            coefficient = coefficient.checked_mul(multiplier).context(RANGE)?;
            places = 0;
        }
        ensure!(
            coefficient.unsigned_abs() <= LIMIT,
            "Legacy decimal coefficient exceeds the safe integer range."
        );
        Self::scaled(coefficient, u8::try_from(places).context(RANGE)?, unit)
    }

    /// Already checked money, quantities and accumulated stock balances
    /// arrive as exact integer coefficients, including large nanounit totals.
    pub(super) fn scaled(units: i128, places: u8, unit: &str) -> Result<Self> {
        Self::reduced(
            units < 0,
            units.unsigned_abs(),
            scale(places)? as u128,
            Unit::parse(unit)?,
        )
    }

    pub(super) fn is_zero(&self) -> bool {
        self.n == 0
    }

    pub(super) fn unit(&self) -> String {
        self.unit.label()
    }

    pub(super) fn display(&self) -> String {
        let mut residual = self.d;
        for factor in [2, 5] {
            while residual % factor == 0 {
                residual /= factor;
            }
        }
        if residual != 1 {
            return format!("{}/{}", self.n, self.d);
        }
        let d = self.d as u128;
        let n = self.n.unsigned_abs();
        let sign = if self.n < 0 { "-" } else { "" };
        let mut output = format!("{sign}{}", n / d);
        let mut remainder = n % d;
        if remainder != 0 {
            output.push('.');
            while remainder != 0 {
                output.push(char::from(b'0' + digit(&mut remainder, d)));
            }
        }
        output
    }

    pub(super) fn add(&self, other: &Self) -> Result<Self> {
        self.sum(other, false)
    }

    pub(super) fn sub(&self, other: &Self) -> Result<Self> {
        self.sum(other, true)
    }

    fn sum(&self, other: &Self, subtract: bool) -> Result<Self> {
        ensure!(self.unit == other.unit, DIMENSIONS);
        let (b, d) = (self.d as u128, other.d as u128);
        let common = gcd(b, d);
        let left = self
            .n
            .unsigned_abs()
            .checked_mul(d / common)
            .context(RANGE)?;
        let right = other
            .n
            .unsigned_abs()
            .checked_mul(b / common)
            .context(RANGE)?;
        let neg = self.n < 0;
        let (negative, n) = if neg == ((other.n < 0) ^ subtract) {
            (neg, left.checked_add(right).context(RANGE)?)
        } else {
            (if left >= right { neg } else { !neg }, left.abs_diff(right))
        };
        // Cancel before multiplying the denominators. For reduced inputs
        // only a factor of the common divisor can still cancel.
        let cancel = gcd(n, common);
        let denominator = (b / common).checked_mul(d / cancel).context(RANGE)?;
        Self::reduced(negative, n / cancel, denominator, self.unit.clone())
    }

    pub(super) fn mul(&self, other: &Self) -> Result<Self> {
        self.product(other, false)
    }

    pub(super) fn div(&self, other: &Self) -> Result<Self> {
        self.product(other, true)
    }

    fn product(&self, other: &Self, divide: bool) -> Result<Self> {
        let (a, b) = (self.n.unsigned_abs(), self.d as u128);
        let (mut c, mut d) = (other.n.unsigned_abs(), other.d as u128);
        if divide {
            ensure!(c != 0, "Cannot divide a measurement by zero.");
            std::mem::swap(&mut c, &mut d);
        }
        let (left, right) = (gcd(a, d), gcd(c, b));
        Self::reduced(
            (self.n < 0) ^ (other.n < 0),
            (a / left).checked_mul(c / right).context(RANGE)?,
            (b / right).checked_mul(d / left).context(RANGE)?,
            self.unit.product(&other.unit, divide)?,
        )
    }

    pub(super) fn round(&self, places: u8) -> Result<Self> {
        let scale = scale(places)? as u128;
        let d = self.d as u128;
        let n = self.n.unsigned_abs();
        let mut remainder = n % d;
        let mut fraction = 0_u128;
        for _ in 0..places {
            fraction = fraction * 10 + u128::from(digit(&mut remainder, d));
        }
        // Round the magnitude, including exact halves, then restore sign.
        fraction += u128::from(remainder * 2 >= d);
        let common = gcd(fraction, scale);
        let denominator = scale / common;
        let numerator = (n / d)
            .checked_mul(denominator)
            .and_then(|v| v.checked_add(fraction / common))
            .context(RANGE)?;
        Self::reduced(self.n < 0, numerator, denominator, self.unit.clone())
    }

    pub(super) fn compare(&self, other: &Self) -> Result<Ordering> {
        ensure!(self.unit == other.unit, DIMENSIONS);
        // Compare successive integer parts. Taking reciprocals of nonzero
        // remainders reverses the order and avoids an overflowing cross product.
        let (mut a, mut b, mut c, mut d) = (self.n, self.d, other.n, other.d);
        let mut reverse = false;
        loop {
            let order = a.div_euclid(b).cmp(&c.div_euclid(d));
            let (r, s) = (a.rem_euclid(b), c.rem_euclid(d));
            if order != Ordering::Equal || r == 0 || s == 0 {
                let order = order.then_with(|| r.cmp(&s));
                return Ok(if reverse { order.reverse() } else { order });
            }
            (a, b, c, d) = (b, r, d, s);
            reverse = !reverse;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scalar(n: i128) -> Measure {
        Measure::scaled(n, 0, "1").unwrap()
    }

    fn ratio(n: i128, d: i128) -> Measure {
        scalar(n).div(&scalar(d)).unwrap()
    }

    #[test]
    fn decimal_inputs_use_canonical_coefficients_and_no_float_products() {
        for (raw, expected) in [
            ("-0.0", "0"),
            ("0.290", "0.29"),
            ("1e-9", "0.000000001"),
            ("-1.25e-7", "-0.000000125"),
            ("1e+15", "1000000000000000"),
            ("9007199254740991", "9007199254740991"),
        ] {
            let value = serde_json::from_str(raw).unwrap();
            let m = Measure::decimal(&value, "USD").unwrap();
            assert_eq!(m.display(), expected);
        }
        let cents = Measure::decimal(&json!(0.29), "USD").unwrap();
        assert_eq!(cents.mul(&scalar(100)).unwrap().display(), "29");
        for value in [
            json!(1e-10),
            json!(1e308),
            json!(-9_007_199_254_740_992_i64),
            json!(900719925474099.2),
            json!("12"),
            json!(null),
            json!([]),
        ] {
            assert!(Measure::decimal(&value, "USD").is_err(), "{value}");
        }
        let stock = Measure::scaled(12_345_678_901_234_567_890, 9, "kg").unwrap();
        assert_eq!(stock.display(), "12345678901.23456789");
        assert!(Measure::scaled(0, 10, "kg").is_err());
    }

    #[test]
    fn dimensions_cancel_with_no_implicit_unit_exchange() {
        let money = Measure::scaled(101, 2, "USD").unwrap();
        let land = Measure::scaled(3, 0, "acre").unwrap();
        let rate = money.div(&land).unwrap();
        assert_eq!(rate.unit(), "USD/acre");
        assert_eq!(rate.display(), "101/300");
        assert_eq!(rate.mul(&land).unwrap(), money);
        assert_eq!(rate.div(&rate).unwrap().unit(), "1");
        assert_eq!(scalar(1).div(&land).unwrap().unit(), "1/acre");
        let composed = Measure::scaled(1, 0, "kg*USD*kg/kg*acre").unwrap();
        assert_eq!(composed.unit(), "USD*kg/acre");
        assert_eq!(Measure::scaled(1, 0, &composed.unit()).unwrap(), composed);
        for unit in ["EUR", "usd", "1", "percentage", "bps", "kg"] {
            let other = Measure::scaled(0, 0, unit).unwrap();
            assert!(money.add(&other).is_err());
            assert!(money.sub(&other).is_err());
            assert!(money.compare(&other).is_err());
        }
        assert!(
            Measure::scaled(1, 0, "percentage")
                .unwrap()
                .compare(&Measure::scaled(100, 0, "bps").unwrap())
                .is_err()
        );
    }

    #[test]
    fn unsafe_or_excessive_unit_expressions_are_refused() {
        for invalid in [
            "",
            "/kg",
            "USD/",
            "1/2",
            "USD/kg/day",
            "kg**m",
            "1*kg",
            "kg^2",
            "kg ",
            "k\ng",
            "kg\0",
            "k\u{200b}g",
            "\u{202e}kg",
            "％",
            "%",
        ] {
            assert!(Measure::scaled(1, 0, invalid).is_err(), "{invalid:?}");
        }
        assert!(Measure::scaled(1, 0, &"a".repeat(65)).is_err());
        assert!(Measure::scaled(1, 0, &["s"; 17].join("*")).is_err());
        let limit = Measure::scaled(1, 0, &["s"; 16].join("*")).unwrap();
        assert!(limit.mul(&limit).is_err());
        assert_eq!(limit.div(&limit).unwrap(), scalar(1));
        let long = Measure::scaled(1, 0, &[&*"a".repeat(64); 3].join("*")).unwrap();
        assert!(long.mul(&long).is_err());
    }

    #[test]
    fn rounding_is_explicit_and_ties_go_away_from_zero() {
        for (n, d, places, expected) in [
            (-1, 2, 0, "-1"),
            (1, 2, 0, "1"),
            (-1, 200, 2, "-0.01"),
            (199, 200, 2, "1"),
            (-199, 200, 2, "-1"),
            (-1, 201, 2, "0"),
            (-1, 6, 9, "-0.166666667"),
            (1, 3, 1, "0.3"),
        ] {
            assert_eq!(ratio(n, d).round(places).unwrap().display(), expected);
        }
        assert_eq!(ratio(-1, 3).display(), "-1/3");
        assert_eq!(ratio(1, 6).add(&ratio(1, 3)).unwrap().display(), "0.5");
        assert_eq!(ratio(1, 6).sub(&ratio(1, 2)).unwrap(), ratio(-1, 3));
        assert!(scalar(1).round(10).is_err());
    }

    #[test]
    fn full_range_comparison_cancellation_and_long_division() {
        let max = i128::MAX;
        let min = scalar(i128::MIN);
        assert_eq!(min.round(9).unwrap().display(), i128::MIN.to_string());
        assert_eq!(min.div(&min).unwrap(), scalar(1));
        assert_eq!(min.sub(&min).unwrap(), scalar(0));
        assert!(min.div(&scalar(-1)).is_err());
        assert!(min.sub(&scalar(1)).is_err());
        assert!(scalar(max).mul(&scalar(2)).is_err());
        assert!(scalar(max).add(&scalar(1)).is_err());
        assert!(scalar(0).div(&scalar(0)).is_err());
        assert!(ratio(1, max).div(&scalar(2)).is_err());
        let half = ratio(max, 2);
        assert_eq!(half.add(&half).unwrap(), scalar(max));
        assert_eq!(half.round(9).unwrap(), half);
        let close = ratio(max, max - 1);
        assert_eq!(close.mul(&ratio(max - 1, max)).unwrap(), scalar(1));
        assert_eq!(
            close.compare(&ratio(max - 1, max - 2)).unwrap(),
            Ordering::Less
        );
        assert_eq!(close.round(9).unwrap(), scalar(1));
        let power = 1_i128 << 126;
        let near_one = ratio(power - 1, power);
        assert_eq!(near_one.display().len(), 128);
        assert!(near_one.display().ends_with("375"));
        assert_eq!(near_one.round(9).unwrap(), scalar(1));
    }

    #[test]
    fn signed_rational_operations_match_small_integer_identities() {
        for a in -7..=7 {
            for b in 1..=7 {
                let left = ratio(a, b);
                for c in -7..=7 {
                    for d in 1..=7 {
                        let right = ratio(c, d);
                        assert_eq!(left.compare(&right).unwrap(), (a * d).cmp(&(b * c)));
                        assert_eq!(left.add(&right).unwrap(), ratio(a * d + b * c, b * d));
                        assert_eq!(left.sub(&right).unwrap(), ratio(a * d - b * c, b * d));
                        assert_eq!(left.mul(&right).unwrap(), ratio(a * c, b * d));
                        if c != 0 {
                            assert_eq!(left.div(&right).unwrap(), ratio(a * d, b * c));
                        }
                    }
                }
            }
        }
    }
}
