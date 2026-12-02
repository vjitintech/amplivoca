//! Double-entry postings for milestone money. Every transaction balances (debits == credits).
//! Rounding remainders always go to the refund side so the owner never pays for rounding.
use shared_kernel::{fee_breakdown, FeeBreakdown, KernelError, Money};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub account: String,
    pub debit: i64,
    pub credit: i64,
}

fn dr(a: &str, v: i64) -> Line {
    Line {
        account: a.into(),
        debit: v,
        credit: 0,
    }
}
fn cr(a: &str, v: i64) -> Line {
    Line {
        account: a.into(),
        debit: 0,
        credit: v,
    }
}

pub fn balanced(lines: &[Line]) -> bool {
    lines.iter().map(|l| l.debit).sum::<i64>() == lines.iter().map(|l| l.credit).sum::<i64>()
        && lines.iter().all(|l| (l.debit == 0) != (l.credit == 0))
}

pub struct Accounts<'a> {
    pub escrow: &'a str,
    pub provider_payable: &'a str,
    pub owner_refund: &'a str,
}

pub fn fund(
    base: Money,
    fee_bps: i64,
    a: &Accounts,
) -> Result<(FeeBreakdown, Vec<Line>), KernelError> {
    let f = fee_breakdown(base, fee_bps)?;
    Ok((
        f,
        vec![
            dr("partner:clearing", f.total_charged.0),
            cr(a.escrow, f.total_charged.0),
        ],
    ))
}

/// Release `share_bps` (0..=10000) of the held amount to the provider; fee and GST are earned only on
/// the released share; the rest is refunded to the owner.
pub fn settle(
    base: Money,
    fee_bps: i64,
    share_bps: i64,
    a: &Accounts,
) -> Result<Vec<Line>, KernelError> {
    if !(0..=10_000).contains(&share_bps) {
        return Err(KernelError::FeeOutOfRange(share_bps));
    }
    let f = fee_breakdown(base, fee_bps)?;
    let held = f.total_charged.0;
    let to_provider = base.bps(share_bps).0;
    let fee = f.platform_fee.bps(share_bps).0;
    let gst = f.gst.bps(share_bps).0;
    let refund = held - to_provider - fee - gst;
    let mut lines = vec![dr(a.escrow, held)];
    for (acc, v) in [
        (a.provider_payable, to_provider),
        ("platform:fees", fee),
        ("tax:gst", gst),
        (a.owner_refund, refund),
    ] {
        if v > 0 {
            lines.push(cr(acc, v));
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Accounts = Accounts {
        escrow: "escrow:m1",
        provider_payable: "payable:p1",
        owner_refund: "refund:o1",
    };

    #[test]
    fn fund_then_full_release() {
        let (f, l) = fund(Money(2_200_000), 1000, &A).unwrap();
        assert_eq!(f.total_charged, Money(2_459_600));
        assert!(balanced(&l));
        let r = settle(Money(2_200_000), 1000, 10_000, &A).unwrap();
        assert!(balanced(&r));
        assert_eq!(
            r,
            vec![
                dr("escrow:m1", 2_459_600),
                cr("payable:p1", 2_200_000),
                cr("platform:fees", 220_000),
                cr("tax:gst", 39_600)
            ]
        );
    }

    #[test]
    fn full_refund_returns_everything() {
        let r = settle(Money(1_000_000), 1000, 0, &A).unwrap();
        assert_eq!(
            r,
            vec![dr("escrow:m1", 1_118_000), cr("refund:o1", 1_118_000)]
        );
    }

    #[test]
    fn partial_split_balances_and_rounds_toward_refund() {
        let r = settle(Money(999_999), 1000, 3333, &A).unwrap();
        assert!(balanced(&r));
        let payable = r.iter().find(|l| l.account == "payable:p1").unwrap().credit;
        assert_eq!(payable, 333_299); // floor(999999 * 0.3333)
    }

    #[test]
    fn every_split_balances() {
        for amount in [1i64, 99, 100, 12_345, 1_000_000, 987_654_321] {
            for share in [0i64, 1, 2500, 5000, 7777, 9999, 10_000] {
                for fee in [0i64, 800, 1000, 1500, 3000] {
                    let r = settle(Money(amount), fee, share, &A).unwrap();
                    assert!(balanced(&r), "{amount} {share} {fee}");
                    assert!(r.iter().all(|l| l.debit >= 0 && l.credit >= 0));
                }
            }
        }
    }

    #[test]
    fn invalid_share_rejected() {
        assert!(settle(Money(100), 1000, 10_001, &A).is_err());
    }
}
