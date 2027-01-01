use serde::{Deserialize, Deserializer, Serialize, de};
use sqlx::Type;
use std::fmt;

/// Non-negative Algerian Dinar amount (>= 0 DZD), stored as BIGINT in PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct NonNegativeDzd(i64);

/// Strictly positive Algerian Dinar amount (> 0 DZD), stored as BIGINT in PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct PositiveDzd(i64);

/// Signed Algerian Dinar amount (may be negative for net profit, variance, or ledger deltas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct SignedDzd(i64);

/// Percentage in Basis Points (0..=10_000, where 10_000 = 100.00%, 2_550 = 25.50%).
/// Eliminates all floating-point percentages for Case 3 shop share and worker caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct BasisPoints(i32);

impl NonNegativeDzd {
    pub const ZERO: Self = Self(0);

    pub fn new(value: i64) -> Result<Self, &'static str> {
        if value < 0 {
            return Err("المبلغ بالدينار لا يمكن أن يكون سالباً");
        }
        Ok(Self(value))
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, &'static str> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or("تجاوز الحد الأقصى للمبلغ (Overflow)")
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, &'static str> {
        let diff = self
            .0
            .checked_sub(rhs.0)
            .ok_or("خطأ طرح في المبلغ (Underflow)")?;
        Self::new(diff)
    }

    pub fn into_positive(self) -> Result<PositiveDzd, &'static str> {
        PositiveDzd::new(self.0)
    }
}

impl From<PositiveDzd> for NonNegativeDzd {
    fn from(v: PositiveDzd) -> Self {
        Self(v.0)
    }
}

impl From<NonNegativeDzd> for SignedDzd {
    fn from(v: NonNegativeDzd) -> Self {
        Self(v.0)
    }
}

impl PositiveDzd {
    pub fn new(value: i64) -> Result<Self, &'static str> {
        if value <= 0 {
            return Err("المبلغ بالدينار يجب أن يكون أكبر تماماً من الصفر");
        }
        Ok(Self(value))
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn as_non_negative(self) -> NonNegativeDzd {
        NonNegativeDzd(self.0)
    }
}

impl SignedDzd {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, &'static str> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or("تجاوز الحد الأقصى للمبلغ الموقّع (Overflow)")
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, &'static str> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or("تجاوز الحد الأدنى للمبلغ الموقّع (Underflow)")
    }
}

impl BasisPoints {
    pub const ZERO: Self = Self(0);
    pub const MAX: Self = Self(10_000);

    pub fn new(bps: i32) -> Result<Self, &'static str> {
        if !(0..=10_000).contains(&bps) {
            return Err("النسبة يجب أن تكون بين 0 و 10000 نقطة أساس (0% إلى 100%)");
        }
        Ok(Self(bps))
    }

    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

fn deserialize_strict_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    struct StrictI64Visitor;

    impl<'de> de::Visitor<'de> for StrictI64Visitor {
        type Value = i64;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("عدد صحيح بالدينار الجزائري بدون فاصلة عشرية")
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            i64::try_from(v).map_err(|_| E::custom("المبلغ يتجاوز الحد المسموح"))
        }

        fn visit_f64<E: de::Error>(self, _v: f64) -> Result<Self::Value, E> {
            Err(E::custom(
                "الأعداد العشرية ممنوعة تماماً؛ أرسل المبلغ كعدد صحيح بالدينار",
            ))
        }
    }

    deserializer.deserialize_any(StrictI64Visitor)
}

impl<'de> Deserialize<'de> for NonNegativeDzd {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        Self::new(v).map_err(de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for PositiveDzd {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        Self::new(v).map_err(de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for SignedDzd {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        Ok(Self::new(v))
    }
}

impl<'de> Deserialize<'de> for BasisPoints {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        let v_i32 = i32::try_from(v).map_err(|_| de::Error::custom("نسبة غير صالحة"))?;
        Self::new(v_i32).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_floats_and_negatives_in_serde() {
        assert!(serde_json::from_str::<NonNegativeDzd>("1500.5").is_err());
        assert!(serde_json::from_str::<NonNegativeDzd>("1500.0").is_err());
        assert!(serde_json::from_str::<NonNegativeDzd>("-1").is_err());
        assert!(serde_json::from_str::<PositiveDzd>("0").is_err());
        assert!(serde_json::from_str::<PositiveDzd>("-500").is_err());
        assert!(serde_json::from_str::<SignedDzd>("12.3").is_err());
        assert!(serde_json::from_str::<BasisPoints>("10001").is_err());
        assert!(serde_json::from_str::<BasisPoints>("-1").is_err());
        assert!(serde_json::from_str::<BasisPoints>("25.5").is_err());
    }

    #[test]
    fn accepts_valid_integers() {
        assert_eq!(serde_json::from_str::<NonNegativeDzd>("0").unwrap().as_i64(), 0);
        assert_eq!(serde_json::from_str::<PositiveDzd>("4500").unwrap().as_i64(), 4500);
        assert_eq!(serde_json::from_str::<SignedDzd>("-500").unwrap().as_i64(), -500);
        assert_eq!(serde_json::from_str::<BasisPoints>("2550").unwrap().as_i32(), 2550);
    }
}
