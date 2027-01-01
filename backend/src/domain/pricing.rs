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
}
