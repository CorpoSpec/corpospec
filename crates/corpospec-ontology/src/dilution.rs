use crate::error::OntologyError;
use serde::{Deserialize, Serialize};

/// Current equity state before a round.
///
/// Invariant enforced by [`DilutionScenario::calculate`]:
/// `founder_shares + option_pool_shares <= total_outstanding`. The option pool
/// is part of the cap table and already counts toward `total_outstanding`;
/// passing values that would push the sum above outstanding double-counts and
/// causes ownership percentages to exceed 100%.
#[derive(Debug, Clone)]
pub struct DilutionScenario {
    /// Total authorized shares across all classes.
    pub total_authorized: u64,
    /// Total shares currently outstanding.
    pub total_outstanding: u64,
    /// Founder's current share count. Must satisfy
    /// `founder_shares + option_pool_shares <= total_outstanding`.
    pub founder_shares: u64,
    /// Existing option pool shares (reserved but not all issued). Counts
    /// toward `total_outstanding`; must satisfy
    /// `founder_shares + option_pool_shares <= total_outstanding`.
    pub option_pool_shares: u64,
}

/// Terms of a proposed funding round.
#[derive(Debug, Clone)]
pub struct RoundTerms {
    /// Investment amount in the round.
    pub investment_amount: f64,
    /// Pre-money valuation.
    pub pre_money_valuation: f64,
    /// New option pool size as percentage of post-money (e.g., 0.10 = 10%).
    ///
    /// Must lie in `[0.0, 1.0)`. The pool sizing formula
    /// `new_pool = pct * base / (1 - pct)` is undefined at `pct == 1.0`
    /// (divide-by-zero) and meaningless outside `[0.0, 1.0)`.
    pub new_option_pool_pct: f64,
}

/// Result of a dilution calculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DilutionResult {
    /// Price per share in the round.
    pub price_per_share: f64,
    /// New shares issued to investors.
    pub new_investor_shares: u64,
    /// New option pool shares created.
    pub new_option_pool_shares: u64,
    /// Post-money valuation.
    pub post_money_valuation: f64,
    /// Total shares outstanding after the round.
    pub total_post_round_shares: u64,
    /// Founder ownership percentage after dilution.
    pub founder_ownership_pct: f64,
    /// Investor ownership percentage.
    pub investor_ownership_pct: f64,
    /// Option pool percentage of post-money.
    pub option_pool_pct: f64,
    /// Other shareholders percentage.
    pub other_pct: f64,
}

impl DilutionScenario {
    /// Model equity dilution for a proposed funding round.
    ///
    /// Deterministic: same inputs always produce same outputs.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::MissingEquityData`] if `pre_money_valuation <= 0`
    /// or `total_outstanding == 0`.
    ///
    /// Returns [`OntologyError::OptionPoolPctOutOfRange`] if
    /// `terms.new_option_pool_pct` is not in `[0.0, 1.0)`. A value of `1.0`
    /// makes the pool sizing denominator zero; negative values or values
    /// `>= 1.0` are not meaningful pool targets.
    ///
    /// Returns [`OntologyError::OverlappingInputs`] if
    /// `founder_shares + option_pool_shares > total_outstanding`. The option
    /// pool is part of the cap table and already counts toward
    /// `total_outstanding`; allowing the sum to exceed outstanding would
    /// double-count those shares and cause ownership percentages to exceed
    /// 100%.
    pub fn calculate(&self, terms: &RoundTerms) -> Result<DilutionResult, OntologyError> {
        if !terms.pre_money_valuation.is_finite() || terms.pre_money_valuation <= 0.0 {
            return Err(OntologyError::MissingEquityData {
                field: "pre_money_valuation must be positive".to_string(),
            });
        }

        if !terms.investment_amount.is_finite() || terms.investment_amount < 0. {
            return Err(OntologyError::InvalidAssumption(
                "Use a finite nonnegative investment.".into(),
            ));
        }
        if self.total_outstanding == 0 {
            return Err(OntologyError::MissingEquityData {
                field: "total_outstanding must be > 0".to_string(),
            });
        }

        // new_option_pool_pct must be in [0.0, 1.0). 1.0 is the divide-by-zero
        // case in the pool sizing formula `pct * base / (1 - pct)`; values
        // outside this range (incl. NaN) are not valid pool targets.
        if !(terms.new_option_pool_pct.is_finite()
            && (0.0..1.0).contains(&terms.new_option_pool_pct))
        {
            return Err(OntologyError::OptionPoolPctOutOfRange {
                pct: terms.new_option_pool_pct,
            });
        }

        // option_pool_shares already counts toward total_outstanding. Reject
        // overlapping inputs so ownership percentages cannot exceed 100%.
        if self
            .founder_shares
            .checked_add(self.option_pool_shares)
            .is_none_or(|n| n > self.total_outstanding)
        {
            return Err(OntologyError::OverlappingInputs {
                founder: self.founder_shares,
                option_pool: self.option_pool_shares,
                total_outstanding: self.total_outstanding,
            });
        }

        let post_money = terms.pre_money_valuation + terms.investment_amount;
        let price_per_share = terms.pre_money_valuation / self.total_outstanding as f64;

        let range = || {
            OntologyError::Computation(
                "Round terms exceed the precise share or valuation range.".into(),
            )
        };
        if self.total_outstanding > crate::flow::MAX_AMOUNT
            || !post_money.is_finite()
            || price_per_share <= 0.
        {
            return Err(range());
        }
        let shares = |amount: f64| -> Result<u64, OntologyError> {
            if !amount.is_finite() || amount.round() > crate::flow::MAX_AMOUNT as f64 {
                return Err(range());
            }
            Ok(amount.round() as u64)
        };
        let new_investor_shares = shares(terms.investment_amount / price_per_share)?;
        if terms.investment_amount > 0. && new_investor_shares == 0 {
            return Err(OntologyError::InvalidAssumption(
                "Investment rounds to zero whole shares.".into(),
            ));
        }

        // Option pool is sized as percentage of post-money shares
        let post_round_before_pool = self.total_outstanding + new_investor_shares;
        let total_post_round = if terms.new_option_pool_pct > 0.0 {
            // Pool comes from pre-money: new pool shares = target_pct * post_round_total
            // post_round_total = pre_existing + new_investors + new_pool
            // new_pool = target_pct * post_round_total
            // post_round_total = post_round_before_pool + new_pool
            // new_pool = target_pct * (post_round_before_pool + new_pool)
            // new_pool * (1 - target_pct) = target_pct * post_round_before_pool
            // new_pool = target_pct * post_round_before_pool / (1 - target_pct)
            let new_pool = shares(
                terms.new_option_pool_pct * post_round_before_pool as f64
                    / (1.0 - terms.new_option_pool_pct),
            )?;
            let total = post_round_before_pool + new_pool;
            (total, new_pool)
        } else {
            (post_round_before_pool, 0u64)
        };

        let (total_shares, new_pool_shares) = total_post_round;
        if total_shares > crate::flow::MAX_AMOUNT {
            return Err(range());
        }

        let founder_pct = self.founder_shares as f64 / total_shares as f64 * 100.0;
        let investor_pct = new_investor_shares as f64 / total_shares as f64 * 100.0;
        let pool_pct =
            (self.option_pool_shares + new_pool_shares) as f64 / total_shares as f64 * 100.0;
        // Compute the residual in whole shares. Subtracting rounded
        // percentages can create a phantom shareholder in a one-owner firm.
        let other_shares = self.total_outstanding - self.founder_shares - self.option_pool_shares;

        Ok(DilutionResult {
            price_per_share,
            new_investor_shares,
            new_option_pool_shares: new_pool_shares,
            post_money_valuation: post_money,
            total_post_round_shares: total_shares,
            founder_ownership_pct: founder_pct,
            investor_ownership_pct: investor_pct,
            option_pool_pct: pool_pct,
            other_pct: other_shares as f64 / total_shares as f64 * 100.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_seed_round_dilution() {
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };

        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.10,
        };

        let result = scenario.calculate(&terms).unwrap();

        // Price per share: $10M / 10M shares = $1
        assert!((result.price_per_share - 1.0).abs() < 0.01);

        // Post-money: $11M
        assert!((result.post_money_valuation - 11_000_000.0).abs() < 1.0);

        // Investor gets ~1M shares
        assert_eq!(result.new_investor_shares, 1_000_000);

        // Founder should be diluted but still majority
        assert!(result.founder_ownership_pct > 70.0);
        assert!(result.founder_ownership_pct < 85.0);

        // All percentages should sum to ~100%
        let total = result.founder_ownership_pct
            + result.investor_ownership_pct
            + result.option_pool_pct
            + result.other_pct;
        assert!((total - 100.0).abs() < 0.1);
    }

    #[test]
    fn zero_valuation_returns_error() {
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };

        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 0.0,
            new_option_pool_pct: 0.10,
        };

        assert!(scenario.calculate(&terms).is_err());
    }

    #[test]
    fn no_option_pool_expansion() {
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };

        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.0,
        };

        let result = scenario.calculate(&terms).unwrap();
        assert_eq!(result.new_option_pool_shares, 0);
        assert!((result.option_pool_pct).abs() < 0.01);
    }

    #[test]
    fn deterministic_same_inputs_same_outputs() {
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 8_000_000,
            option_pool_shares: 2_000_000,
        };

        let terms = RoundTerms {
            investment_amount: 2_000_000.0,
            pre_money_valuation: 8_000_000.0,
            new_option_pool_pct: 0.15,
        };

        let r1 = scenario.calculate(&terms).unwrap();
        let r2 = scenario.calculate(&terms).unwrap();

        assert_eq!(r1.founder_ownership_pct, r2.founder_ownership_pct);
        assert_eq!(r1.investor_ownership_pct, r2.investor_ownership_pct);
        assert_eq!(r1.total_post_round_shares, r2.total_post_round_shares);
    }

    // --- Edge / invariant cases --------------------------------------

    #[test]
    fn negative_pre_money_returns_error() {
        let scenario = DilutionScenario {
            total_authorized: 1_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: -1.0,
            new_option_pool_pct: 0.0,
        };
        // pre_money <= 0 (negative) is rejected.
        assert!(scenario.calculate(&terms).is_err());
    }

    #[test]
    fn zero_outstanding_returns_error() {
        // Outstanding == 0 cannot define a price-per-share — must error.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 0,
            founder_shares: 0,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.0,
        };
        assert!(scenario.calculate(&terms).is_err());
    }

    #[test]
    fn post_money_equals_pre_money_plus_investment() {
        // Invariant: post_money = pre_money + investment, regardless of pool.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };
        for pool_pct in [0.0, 0.05, 0.10, 0.20] {
            let terms = RoundTerms {
                investment_amount: 3_000_000.0,
                pre_money_valuation: 12_000_000.0,
                new_option_pool_pct: pool_pct,
            };
            let r = scenario.calculate(&terms).unwrap();
            assert!(
                (r.post_money_valuation - 15_000_000.0).abs() < 1e-9,
                "post-money invariant broken at pool_pct {pool_pct}: got {}",
                r.post_money_valuation
            );
        }
    }

    #[test]
    fn ownership_percentages_sum_to_one_hundred() {
        // Sanity invariant across diverse scenarios where the cap-table
        // accounting is internally consistent (founder + existing pool
        // <= total_outstanding). Overlapping inputs are now rejected up front
        // by `calculate()` (see `overlapping_inputs_rejected`).
        let cases = [
            // (auth, out, founder, pool, inv, pre, pool_pct)
            (
                10_000_000u64,
                10_000_000u64,
                10_000_000u64,
                0u64,
                1_000_000.0_f64,
                10_000_000.0_f64,
                0.10_f64,
            ),
            (
                10_000_000,
                10_000_000,
                8_000_000,
                2_000_000,
                5_000_000.0,
                20_000_000.0,
                0.0,
            ),
            (
                10_000_000,
                5_000_000,
                5_000_000,
                0,
                500_000.0,
                5_000_000.0,
                0.05,
            ),
        ];
        for (auth, out, founder, pool, inv, pre, pool_pct) in cases {
            let s = DilutionScenario {
                total_authorized: auth,
                total_outstanding: out,
                founder_shares: founder,
                option_pool_shares: pool,
            };
            let t = RoundTerms {
                investment_amount: inv,
                pre_money_valuation: pre,
                new_option_pool_pct: pool_pct,
            };
            let r = s.calculate(&t).unwrap();
            let total = r.founder_ownership_pct
                + r.investor_ownership_pct
                + r.option_pool_pct
                + r.other_pct;
            assert!(
                (total - 100.0).abs() < 0.5,
                "percentages sum != 100 ({total}) for case auth={auth} out={out} founder={founder} pool={pool} inv={inv} pre={pre} pp={pool_pct}",
            );
        }
    }

    #[test]
    fn overlapping_inputs_rejected() {
        // founder + option_pool > outstanding is now rejected up front,
        // because option_pool_shares already counts toward outstanding and
        // adding them on top double-counts (sums > 100%).
        let s = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,    // == outstanding
            option_pool_shares: 2_000_000, // overlaps with outstanding
        };
        let t = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.0,
        };
        let err = s.calculate(&t).expect_err("must reject overlapping inputs");
        assert!(
            matches!(
                err,
                OntologyError::OverlappingInputs {
                    founder: 10_000_000,
                    option_pool: 2_000_000,
                    total_outstanding: 10_000_000,
                }
            ),
            "expected OverlappingInputs, got {err:?}"
        );
    }

    #[test]
    fn other_pct_floored_at_zero() {
        // The implementation does `other = (100 - founder - investor - pool).max(0)`.
        // Construct a scenario where founder + investor + pool > 100 due to rounding,
        // and verify other_pct is non-negative.
        let scenario = DilutionScenario {
            total_authorized: 1_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000, // 100% pre-round
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: 0.05,
        };
        let r = scenario.calculate(&terms).unwrap();
        assert!(r.other_pct >= 0.0, "other_pct must be floored at 0");
    }

    #[test]
    fn price_per_share_uses_pre_money_outstanding() {
        // price_per_share = pre_money / total_outstanding (NOT post_money).
        let scenario = DilutionScenario {
            total_authorized: 5_000_000,
            total_outstanding: 5_000_000,
            founder_shares: 5_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 5_000_000.0,
            new_option_pool_pct: 0.0,
        };
        let r = scenario.calculate(&terms).unwrap();
        // 5_000_000 / 5_000_000 = 1.0 per share
        assert!((r.price_per_share - 1.0).abs() < 1e-9);
        // Investor gets investment / price = 1_000_000 shares
        assert_eq!(r.new_investor_shares, 1_000_000);
    }

    #[test]
    fn larger_pre_money_means_lower_dilution() {
        // Higher valuation -> founder retains more.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };
        let small_pre = scenario
            .calculate(&RoundTerms {
                investment_amount: 1_000_000.0,
                pre_money_valuation: 5_000_000.0,
                new_option_pool_pct: 0.0,
            })
            .unwrap();
        let big_pre = scenario
            .calculate(&RoundTerms {
                investment_amount: 1_000_000.0,
                pre_money_valuation: 50_000_000.0,
                new_option_pool_pct: 0.0,
            })
            .unwrap();
        assert!(
            big_pre.founder_ownership_pct > small_pre.founder_ownership_pct,
            "higher pre-money should mean less founder dilution"
        );
    }

    #[test]
    fn pool_pct_below_one_handles_high_dilution() {
        // High-but-finite pool target (0.5) exercises the dilutive path
        // without tripping the divide-by-zero at pct == 1.0.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: 0.5,
        };
        let r = scenario.calculate(&terms).unwrap();
        // pool_pct should be approximately 50% of post-round shares.
        assert!(
            (r.option_pool_pct - 50.0).abs() < 1.0,
            "expected ~50% pool pct, got {}",
            r.option_pool_pct
        );
        // Founder ownership is heavily diluted but still > 0.
        assert!(r.founder_ownership_pct > 0.0);
        assert!(r.founder_ownership_pct < 50.0);
    }

    #[test]
    fn pool_pct_at_one_rejected() {
        // pct == 1.0 is the divide-by-zero boundary in `pct * base / (1 - pct)`.
        // It must be rejected with OptionPoolPctOutOfRange rather than
        // overflowing to u64::MAX and panicking on the subsequent add.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: 1.0,
        };
        let err = scenario
            .calculate(&terms)
            .expect_err("pct == 1.0 must be rejected");
        assert!(
            matches!(err, OntologyError::OptionPoolPctOutOfRange { pct } if pct == 1.0),
            "expected OptionPoolPctOutOfRange{{pct: 1.0}}, got {err:?}"
        );
    }

    #[test]
    fn pool_pct_above_one_rejected() {
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: 1.5,
        };
        let err = scenario
            .calculate(&terms)
            .expect_err("pct > 1.0 must be rejected");
        assert!(matches!(
            err,
            OntologyError::OptionPoolPctOutOfRange { pct } if pct == 1.5
        ));
    }

    #[test]
    fn pool_pct_negative_rejected() {
        // Negative pct used to be rejected via the post-round error path;
        // now it is caught by the input-range guard alongside pct >= 1.0.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: -0.1,
        };
        let err = scenario
            .calculate(&terms)
            .expect_err("negative pct must be rejected");
        assert!(matches!(err, OntologyError::OptionPoolPctOutOfRange { .. }));
    }

    #[test]
    fn pool_pct_just_below_one_succeeds() {
        // pct = 0.999 is right at the boundary but still finite. Validates
        // the guard does not over-reject and the dilutive path computes.
        let scenario = DilutionScenario {
            total_authorized: 100_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: 0.999,
        };
        let r = scenario.calculate(&terms).unwrap();
        // ~99.9% of post-round shares are pool — founder is virtually wiped.
        assert!(
            (r.option_pool_pct - 99.9).abs() < 0.5,
            "expected ~99.9% pool, got {}",
            r.option_pool_pct
        );
        assert!(r.founder_ownership_pct < 1.0);
    }

    #[test]
    fn founder_plus_pool_equals_outstanding_succeeds() {
        // Boundary case: founder + pool == outstanding exactly. This is the
        // largest legal value the overlap guard must accept.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 8_000_000,
            option_pool_shares: 2_000_000,
        };
        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.0,
        };
        let r = scenario.calculate(&terms).unwrap();
        let sum =
            r.founder_ownership_pct + r.investor_ownership_pct + r.option_pool_pct + r.other_pct;
        assert!(
            (sum - 100.0).abs() < 0.5,
            "boundary case must sum to ~100%, got {sum}"
        );
    }

    #[test]
    fn nan_pool_pct_rejected() {
        // NaN must not be silently accepted; the (0.0..1.0) check rejects it.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 1_000_000,
            founder_shares: 1_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 100_000.0,
            pre_money_valuation: 1_000_000.0,
            new_option_pool_pct: f64::NAN,
        };
        let err = scenario
            .calculate(&terms)
            .expect_err("NaN must be rejected");
        assert!(matches!(err, OntologyError::OptionPoolPctOutOfRange { .. }));
    }

    #[test]
    fn option_pool_creates_new_pool_shares() {
        // 10% pool target on a 10M-share base + 1M investor shares should
        // create roughly 1.222M new pool shares: pool = 0.1 * 11M / 0.9.
        let scenario = DilutionScenario {
            total_authorized: 10_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 10_000_000,
            option_pool_shares: 0,
        };
        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.10,
        };
        let r = scenario.calculate(&terms).unwrap();
        // Expected: 0.1 * 11_000_000 / 0.9 ≈ 1_222_222
        let expected = (0.1_f64 * 11_000_000.0 / 0.9).round() as u64;
        let diff = r.new_option_pool_shares.abs_diff(expected);
        assert!(
            diff <= 2,
            "new pool shares {} not within 2 of expected {expected}",
            r.new_option_pool_shares
        );
        // option_pool_pct should be approximately 10%
        assert!(
            (r.option_pool_pct - 10.0).abs() < 0.5,
            "option_pool_pct expected ~10%, got {}",
            r.option_pool_pct
        );
    }

    #[test]
    fn existing_option_pool_is_aggregated() {
        // option_pool_pct includes both pre-existing and newly-created pool shares.
        let scenario = DilutionScenario {
            total_authorized: 12_000_000,
            total_outstanding: 10_000_000,
            founder_shares: 8_000_000,
            option_pool_shares: 2_000_000,
        };
        let terms = RoundTerms {
            investment_amount: 1_000_000.0,
            pre_money_valuation: 10_000_000.0,
            new_option_pool_pct: 0.0, // no new pool
        };
        let r = scenario.calculate(&terms).unwrap();
        // Pool retains the existing 2M shares regardless.
        assert!(r.option_pool_pct > 0.0);
        // Total should be founder + existing pool + new investor = 11M.
        assert_eq!(r.total_post_round_shares, 11_000_000);
    }
}
