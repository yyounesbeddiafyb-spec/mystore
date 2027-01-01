use serde::{Deserialize, Deserializer, Serialize, de};
use sqlx::Type;
use std::fmt;

/// Strictly positive fabric length for a single line item in centimeters (> 0).
/// Example: 250 = 2.50 m, 325 = 3.25 m. Stored as INTEGER in PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct PositiveCm(i32);

/// Non-negative cumulative fabric stock balance in centimeters (>= 0).
/// Stored as BIGINT (i64) in PostgreSQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct StockCentimeters(i64);

impl PositiveCm {
    pub fn new(value: i32) -> Result<Self, &'static str> {
        if value <= 0 {
            return Err("طول القماش بالسنتيمتر يجب أن يكون أكبر تماماً من الصفر");
        }
        Ok(Self(value))
    }

    pub const fn as_i32(self) -> i32 {
        self.0
    }

    pub const fn as_i64(self) -> i64 {
        self.0 as i64
    }
}

impl StockCentimeters {
    pub const ZERO: Self = Self(0);

    pub fn new(value: i64) -> Result<Self, &'static str> {
        if value < 0 {
            return Err("رصيد القماش بالسنتيمتر لا يمكن أن يكون سالباً");
        }
        Ok(Self(value))
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, rhs: i64) -> Result<Self, &'static str> {
        let sum = self
            .0
            .checked_add(rhs)
            .ok_or("تجاوز الحد الأقصى لرصيد القماش (Overflow)")?;
        Self::new(sum)
    }

    pub fn checked_sub(self, rhs: i64) -> Result<Self, &'static str> {
        let diff = self
            .0
            .checked_sub(rhs)
            .ok_or("رصيد القماش غير كافٍ (Underflow)")?;
        Self::new(diff)
    }
}

fn deserialize_strict_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    struct StrictCmVisitor;

    impl<'de> de::Visitor<'de> for StrictCmVisitor {
        type Value = i64;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("عدد صحيح بالسنتيمتر بدون فاصلة عشرية")
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            i64::try_from(v).map_err(|_| E::custom("الطول يتجاوز الحد المسموح"))
        }

        fn visit_f64<E: de::Error>(self, _v: f64) -> Result<Self::Value, E> {
            Err(E::custom(
                "الأعداد العشرية ممنوعة؛ أرسل الطول كعدد صحيح بالسنتيمتر (مثلاً 250 لـ 2.5 م)",
            ))
        }
    }

    deserializer.deserialize_any(StrictCmVisitor)
}

impl<'de> Deserialize<'de> for PositiveCm {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        let v_i32 = i32::try_from(v).map_err(|_| de::Error::custom("الطول يتجاوز الحد المسموح"))?;
        Self::new(v_i32).map_err(de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for StockCentimeters {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = deserialize_strict_i64(deserializer)?;
        Self::new(v).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_measurements() {
        assert!(serde_json::from_str::<PositiveCm>("0").is_err());
        assert!(serde_json::from_str::<PositiveCm>("-250").is_err());
        assert!(serde_json::from_str::<PositiveCm>("2.5").is_err());
        assert!(serde_json::from_str::<StockCentimeters>("-1").is_err());
        assert!(serde_json::from_str::<StockCentimeters>("10.5").is_err());
    }

    #[test]
    fn accepts_valid_measurements() {
        assert_eq!(serde_json::from_str::<PositiveCm>("325").unwrap().as_i32(), 325);
        assert_eq!(serde_json::from_str::<StockCentimeters>("0").unwrap().as_i64(), 0);
        assert_eq!(
            serde_json::from_str::<StockCentimeters>("50000").unwrap().as_i64(),
            50_000
        );
    }
}
