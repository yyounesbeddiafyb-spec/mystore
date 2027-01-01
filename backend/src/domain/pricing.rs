use crate::domain::measurements::PositiveCm;
use crate::domain::money::{BasisPoints, NonNegativeDzd};

/// Deterministic Round Half-Up fabric price calculation:
/// Formula: floor((length_cm * price_per_meter_dzd + 50) / 100)
/// Matches SQL `calc_fabric_amount_dzd` and Kotlin `DzdMath.calcFabricAmount` verbatim.
pub fn calc_fabric_amount_dzd(
    length_cm: PositiveCm,
    price_per_meter_dzd: NonNegativeDzd,
) -> Result<NonNegativeDzd, &'static str> {
    let numerator = i128::from(length_cm.as_i32())
        .checked_mul(i128::from(price_per_meter_dzd.as_i64()))
        .and_then(|v| v.checked_add(50))
        .ok_or("Overflow أثناء حساب سعر القماش")?;

    let result_i64 =
        i64::try_from(numerator / 100).map_err(|_| "النتيجة تتجاوز الحد الأقصى لـ i64")?;
    NonNegativeDzd::new(result_i64)
}

/// Zero-Drift MWAC deduction for fabric inventory (Account 1210):
/// - On full stock exhaustion (`deduct_cm == current_cm`), returns exact `current_value_dzd`
///   so `available_cm == 0 <=> inventory_value_dzd == 0` holds unconditionally.
/// - On partial deduction, uses i128 round-half-up capped at `current_value_dzd`.
pub fn calc_mwac_deduction_dzd(
    deduct_cm: i64,
    current_cm: i64,
    current_value_dzd: i64,
) -> Result<NonNegativeDzd, &'static str> {
    if deduct_cm <= 0 || current_cm <= 0 || deduct_cm > current_cm || current_value_dzd < 0 {
        return Err("معطيات خصم MWAC غير صالحة");
    }
    if deduct_cm == current_cm {
        return NonNegativeDzd::new(current_value_dzd);
    }
    let num = i128::from(deduct_cm)
        .checked_mul(i128::from(current_value_dzd))
        .and_then(|v| v.checked_add(i128::from(current_cm / 2)))
        .ok_or("Overflow أثناء حساب خصم MWAC")?;

    let cogs_i64 = i64::try_from(num / i128::from(current_cm))
        .map_err(|_| "Overflow في نتيجة MWAC")?
        .min(current_value_dzd);
    NonNegativeDzd::new(cogs_i64)
}

/// Computes the updated weighted-average purchase price per meter for display & price history:
/// Formula: floor((inventory_value_dzd * 100 + floor(available_cm / 2)) / available_cm)
pub fn calc_mwac_unit_price_per_meter_dzd(
    available_cm: i64,
    inventory_value_dzd: i64,
) -> Result<NonNegativeDzd, &'static str> {
    if available_cm <= 0 || inventory_value_dzd < 0 {
        return Err("لا يمكن حساب متوسط السعر لمخزون فارغ أو سالب");
    }
    let num = i128::from(inventory_value_dzd)
        .checked_mul(100)
        .and_then(|v| v.checked_add(i128::from(available_cm / 2)))
        .ok_or("Overflow أثناء حساب متوسط سعر المتر")?;
    let unit = i64::try_from(num / i128::from(available_cm)).map_err(|_| "Overflow")?;
    NonNegativeDzd::new(unit)
}

/// Sequential MWAC deduction for multiple items sharing the same fabric within one order/sale.
/// Updates `(rem_cm, rem_value)` after each item to prevent `±1 DZD` drift and guarantee
/// `available_cm == 0 <=> inventory_value_dzd == 0`.
pub fn deduct_mwac_sequential(
    initial_cm: i64,
    initial_value_dzd: i64,
    item_lengths: &[PositiveCm],
) -> Result<(Vec<NonNegativeDzd>, i64, i64), &'static str> {
    let mut rem_cm = initial_cm;
    let mut rem_val = initial_value_dzd;
    let mut results = Vec::with_capacity(item_lengths.len());

    for &len in item_lengths {
        let qty = len.as_i64();
        let cost = calc_mwac_deduction_dzd(qty, rem_cm, rem_val)?;
        rem_cm = rem_cm
            .checked_sub(qty)
            .ok_or("كمية القماش المتوفرة غير كافية")?;
        rem_val = rem_val
            .checked_sub(cost.as_i64())
            .ok_or("قيمة المخزون الدفترية غير كافية")?;
        results.push(cost);
    }

    debug_assert!((rem_cm == 0) == (rem_val == 0) || rem_cm > 0);
    Ok((results, rem_cm, rem_val))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailoringCutRule {
    FixedDzd(NonNegativeDzd),
    PercentageBps(BasisPoints),
}

/// Splits Case 3 (`TAILORING_ONLY`) total amount into `(shop_share_dzd, tailor_share_dzd)`.
/// Guarantees `shop_share + tailor_share == total_dzd` and never produces negative tailor share.
pub fn split_tailoring_only_amount(
    total_dzd: NonNegativeDzd,
    rule: TailoringCutRule,
) -> Result<(NonNegativeDzd, NonNegativeDzd), &'static str> {
    let shop_share = match rule {
        TailoringCutRule::FixedDzd(fixed) => {
            NonNegativeDzd::new(fixed.as_i64().min(total_dzd.as_i64()))?
        }
        TailoringCutRule::PercentageBps(bps) => {
            let num = i128::from(total_dzd.as_i64())
                .checked_mul(i128::from(bps.as_i32()))
                .and_then(|v| v.checked_add(5_000))
                .ok_or("Overflow أثناء حساب حصة المحل")?;
            let cut = i64::try_from(num / 10_000).map_err(|_| "Overflow")?;
            NonNegativeDzd::new(cut)?
        }
    };

    let tailor_share = total_dzd.checked_sub(shop_share)?;
    debug_assert_eq!(
        shop_share.as_i64() + tailor_share.as_i64(),
        total_dzd.as_i64()
    );
    Ok((shop_share, tailor_share))
}

/// Computes maximum allowed worker concession cap strictly from public `total_amount_dzd`
/// (NEVER from hidden `shop_share_dzd` — Anti-Oracle guarantee).
pub fn calc_max_worker_concession_dzd(
    total_amount_dzd: NonNegativeDzd,
    max_concession_bps: BasisPoints,
) -> Result<NonNegativeDzd, &'static str> {
    let num = i128::from(total_amount_dzd.as_i64())
        .checked_mul(i128::from(max_concession_bps.as_i32()))
        .and_then(|v| v.checked_add(5_000))
        .ok_or("Overflow أثناء حساب سقف التخفيض")?;
    let cap = i64::try_from(num / 10_000).map_err(|_| "Overflow")?;
    NonNegativeDzd::new(cap)
}

/// Splits a positive tailor ledger increase (`+increase_dzd`, e.g. piece-rate allocation,
/// monthly salary accrual, or payout reversal) across:
/// - `credit_1150` (`TAILOR_ADVANCES`): settles any negative balance (active advance) first
/// - `credit_2200` (`TAILOR_PAYABLE`): remaining amount increases liability owed to tailor
///
/// Invariant: `credit_1150 + credit_2200 == increase_dzd`, and preserves:
/// `GL_2200 = max(new_net, 0)` and `GL_1150 = max(-new_net, 0)`.
pub fn split_tailor_increase(current_net_balance_dzd: i64, increase_dzd: i64) -> (i64, i64) {
    debug_assert!(increase_dzd >= 0);
    let active_advance = if current_net_balance_dzd < 0 {
        current_net_balance_dzd.saturating_neg()
    } else {
        0
    };
    let credit_1150 = increase_dzd.min(active_advance);
    let credit_2200 = increase_dzd - credit_1150;
    (credit_1150, credit_2200)
}

/// Splits a negative tailor ledger decrease (`-decrease_dzd`, e.g. cash advance or payout) across:
/// - `debit_2200` (`TAILOR_PAYABLE`): draws down positive payable balance first
/// - `debit_1150` (`TAILOR_ADVANCES`): any excess becomes a receivable advance asset
///
/// Invariant: `debit_2200 + debit_1150 == decrease_dzd`, and preserves:
/// `GL_2200 = max(new_net, 0)` and `GL_1150 = max(-new_net, 0)`.
pub fn split_tailor_decrease(current_net_balance_dzd: i64, decrease_dzd: i64) -> (i64, i64) {
    debug_assert!(decrease_dzd >= 0);
    let current_payable = current_net_balance_dzd.max(0);
    let debit_2200 = decrease_dzd.min(current_payable);
    let debit_1150 = decrease_dzd - debit_2200;
    (debit_2200, debit_1150)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fabric_amount_round_half_up() {
        // 325 cm * 1600 DZD/m = 5200 exact
        assert_eq!(
            calc_fabric_amount_dzd(PositiveCm::new(325).unwrap(), NonNegativeDzd::new(1600).unwrap())
                .unwrap()
                .as_i64(),
            5200
        );
        // 150 cm * 1001 DZD/m = 1501.5 -> 1502 (round half-up)
        assert_eq!(
            calc_fabric_amount_dzd(PositiveCm::new(150).unwrap(), NonNegativeDzd::new(1001).unwrap())
                .unwrap()
                .as_i64(),
            1502
        );
        // 149 cm * 1001 DZD/m = 1491.49 -> 1491
        assert_eq!(
            calc_fabric_amount_dzd(PositiveCm::new(149).unwrap(), NonNegativeDzd::new(1001).unwrap())
                .unwrap()
                .as_i64(),
            1491
        );
    }

    #[test]
    fn sequential_mwac_prevents_one_dzd_drift_on_full_depletion() {
        // ATK-03 edge case: 650 cm with book value 1001 DZD, deducted as 325 cm + 325 cm
        let items = [PositiveCm::new(325).unwrap(), PositiveCm::new(325).unwrap()];
        let (costs, rem_cm, rem_val) = deduct_mwac_sequential(650, 1001, &items).unwrap();
        assert_eq!(costs[0].as_i64(), 501);
        assert_eq!(costs[1].as_i64(), 500);
        assert_eq!(costs[0].as_i64() + costs[1].as_i64(), 1001);
        assert_eq!(rem_cm, 0);
        assert_eq!(rem_val, 0);
    }

    #[test]
    fn case_3_tailoring_cut_fixed_and_percentage() {
        // Fixed 1000 out of 4500 => shop 1000, tailor 3500
        let (shop, tailor) = split_tailoring_only_amount(
            NonNegativeDzd::new(4500).unwrap(),
            TailoringCutRule::FixedDzd(NonNegativeDzd::new(1000).unwrap()),
        )
        .unwrap();
        assert_eq!(shop.as_i64(), 1000);
        assert_eq!(tailor.as_i64(), 3500);

        // Fixed 1000 out of 600 => capped at 600, tailor 0 (never negative)
        let (shop, tailor) = split_tailoring_only_amount(
            NonNegativeDzd::new(600).unwrap(),
            TailoringCutRule::FixedDzd(NonNegativeDzd::new(1000).unwrap()),
        )
        .unwrap();
        assert_eq!(shop.as_i64(), 600);
        assert_eq!(tailor.as_i64(), 0);

        // Percentage 22.5% (2250 bps) of 4500 = 1012.5 -> 1013 shop, 3487 tailor
        let (shop, tailor) = split_tailoring_only_amount(
            NonNegativeDzd::new(4500).unwrap(),
            TailoringCutRule::PercentageBps(BasisPoints::new(2250).unwrap()),
        )
        .unwrap();
        assert_eq!(shop.as_i64(), 1013);
        assert_eq!(tailor.as_i64(), 3487);
        assert_eq!(shop.as_i64() + tailor.as_i64(), 4500);
    }

    #[test]
    fn tailor_payable_and_advance_crossing_zero_is_exact() {
        // Monthly tailor starts at 0, takes 10,000 advance -> Dr 2200 = 0, Dr 1150 = 10,000 (net = -10,000)
        assert_eq!(split_tailor_decrease(0, 10_000), (0, 10_000));
        // End of month salary 40,000 -> Cr 1150 = 10,000, Cr 2200 = 30,000 (net = +30,000)
        assert_eq!(split_tailor_increase(-10_000, 40_000), (10_000, 30_000));
        // Piece-rate tailor at +2,000 takes 5,000 advance -> Dr 2200 = 2,000, Dr 1150 = 3,000 (net = -3,000)
        assert_eq!(split_tailor_decrease(2_000, 5_000), (2_000, 3_000));
        // Earns 1,200 piece -> still negative (-1,800): Cr 1150 = 1,200, Cr 2200 = 0
        assert_eq!(split_tailor_increase(-3_000, 1_200), (1_200, 0));
        // Earns 3,000 piece -> crosses to +1,200: Cr 1150 = 1,800, Cr 2200 = 1,200
        assert_eq!(split_tailor_increase(-1_800, 3_000), (1_800, 1_200));
    }
}
