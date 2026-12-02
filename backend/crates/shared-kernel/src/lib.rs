//! Shared kernel: money, fee maths and small value types used by every module.
//! Money is always integer paise — never floating point.

use serde::{Deserialize, Serialize};

/// Amount in paise (1 INR = 100 paise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Money = Money(0);
    pub fn paise(self) -> i64 {
        self.0
    }
    pub fn checked_add(self, o: Money) -> Option<Money> {
        self.0.checked_add(o.0).map(Money)
    }
    /// Multiply by basis points (1/10000), rounding down.
    pub fn bps(self, bps: i64) -> Money {
        Money(((self.0 as i128 * bps as i128) / 10_000) as i64)
    }
    /// Format as Indian rupees with lakh grouping, e.g. ₹1,25,000.50
    pub fn format_inr(self) -> String {
        let neg = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let rupees = abs / 100;
        let paise = abs % 100;
        let s = rupees.to_string();
        let grouped = if s.len() <= 3 {
            s
        } else {
            let (head, tail) = s.split_at(s.len() - 3);
            let mut parts = Vec::new();
            let mut h = head.to_string();
            while h.len() > 2 {
                let cut = h.len() - 2;
                parts.push(h[cut..].to_string());
                h.truncate(cut);
            }
            if !h.is_empty() {
                parts.push(h);
            }
            parts.reverse();
            format!("{},{}", parts.join(","), tail)
        };
        let body = if paise == 0 {
            format!("₹{grouped}")
        } else {
            format!("₹{grouped}.{paise:02}")
        };
        if neg {
            format!("-{body}")
        } else {
            body
        }
    }
}

/// GST rate on platform fee, in basis points (18%).
pub const GST_BPS: i64 = 1_800;

/// The three separately disclosed money lines plus tax, per the business rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FeeBreakdown {
    pub base: Money,
    pub platform_fee: Money,
    pub gst: Money,
    pub total_charged: Money,
}

/// Compute platform fee and GST on a base amount. `fee_bps` must be 0..=3000.
pub fn fee_breakdown(base: Money, fee_bps: i64) -> Result<FeeBreakdown, KernelError> {
    if base.0 < 0 {
        return Err(KernelError::NegativeAmount);
    }
    if !(0..=3_000).contains(&fee_bps) {
        return Err(KernelError::FeeOutOfRange(fee_bps));
    }
    let platform_fee = base.bps(fee_bps);
    let gst = platform_fee.bps(GST_BPS);
    let total = Money(base.0 + platform_fee.0 + gst.0);
    Ok(FeeBreakdown {
        base,
        platform_fee,
        gst,
        total_charged: total,
    })
}

/// Campaign money lines: lead compensation, participant incentives, platform fee (+GST).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CampaignBudget {
    pub lead_compensation: Money,
    pub participant_incentives: Money,
    pub platform_fee: Money,
    pub gst: Money,
    pub total: Money,
}

pub fn campaign_budget(
    lead_fee: Money,
    incentive_each: Money,
    participants: i64,
    fee_bps: i64,
) -> Result<CampaignBudget, KernelError> {
    if participants <= 0 {
        return Err(KernelError::InvalidCount);
    }
    let incentives = Money(
        incentive_each
            .0
            .checked_mul(participants)
            .ok_or(KernelError::Overflow)?,
    );
    let base = lead_fee
        .checked_add(incentives)
        .ok_or(KernelError::Overflow)?;
    let fb = fee_breakdown(base, fee_bps)?;
    Ok(CampaignBudget {
        lead_compensation: lead_fee,
        participant_incentives: incentives,
        platform_fee: fb.platform_fee,
        gst: fb.gst,
        total: fb.total_charged,
    })
}

/// Non-overlapping follower bands, per platform (never summed across platforms).
pub fn follower_band(followers: i64) -> &'static str {
    match followers {
        i64::MIN..=9_999 => "nano",
        10_000..=99_999 => "micro",
        100_000..=499_999 => "mid",
        500_000..=999_999 => "macro",
        _ => "mega",
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KernelError {
    #[error("amount cannot be negative")]
    NegativeAmount,
    #[error("platform fee {0} bps is outside 0..=3000")]
    FeeOutOfRange(i64),
    #[error("count must be positive")]
    InvalidCount,
    #[error("arithmetic overflow")]
    Overflow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_and_gst_are_floored_and_sum() {
        let b = fee_breakdown(Money(1_000_000), 1_000).unwrap(); // ₹10,000 at 10%
        assert_eq!(b.platform_fee, Money(100_000));
        assert_eq!(b.gst, Money(18_000));
        assert_eq!(b.total_charged, Money(1_118_000));
    }

    #[test]
    fn fee_rounds_down() {
        let b = fee_breakdown(Money(999), 1_000).unwrap();
        assert_eq!(b.platform_fee, Money(99));
        assert_eq!(b.gst, Money(17));
    }

    #[test]
    fn fee_range_enforced() {
        assert_eq!(
            fee_breakdown(Money(100), 3_001),
            Err(KernelError::FeeOutOfRange(3_001))
        );
        assert_eq!(
            fee_breakdown(Money(-1), 100),
            Err(KernelError::NegativeAmount)
        );
    }

    #[test]
    fn campaign_budget_lines() {
        let c = campaign_budget(Money(2_000_000), Money(20_000), 100, 1_000).unwrap();
        assert_eq!(c.participant_incentives, Money(2_000_000));
        assert_eq!(c.platform_fee, Money(400_000));
        assert_eq!(c.gst, Money(72_000));
        assert_eq!(c.total, Money(4_472_000));
        assert!(campaign_budget(Money(1), Money(1), 0, 100).is_err());
    }

    #[test]
    fn bands_do_not_overlap() {
        assert_eq!(follower_band(9_999), "nano");
        assert_eq!(follower_band(10_000), "micro");
        assert_eq!(follower_band(99_999), "micro");
        assert_eq!(follower_band(100_000), "mid");
        assert_eq!(follower_band(500_000), "macro");
        assert_eq!(follower_band(1_000_000), "mega");
    }

    #[test]
    fn inr_formatting_uses_lakh_grouping() {
        assert_eq!(Money(12_500_050).format_inr(), "₹1,25,000.50");
        assert_eq!(Money(99_900).format_inr(), "₹999");
        assert_eq!(Money(1_000_000_000).format_inr(), "₹1,00,00,000");
    }
}
