use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use chrono_tz::Africa::Algiers;

use crate::error::AppError;

/// Returns the current calendar date in Algeria (`Africa/Algiers`, UTC+1).
pub fn today_algiers() -> NaiveDate {
    Utc::now().with_timezone(&Algiers).date_naive()
}

/// Converts an inclusive local date range `[from_date, to_date]` in `Africa/Algiers`
/// into a SARGable half-open UTC timestamp range `[start_utc, end_utc_exclusive)`
/// so PostgreSQL can use `idx_journal_entries_date` efficiently.
pub fn algiers_date_range_to_utc_bounds(
    from_date: NaiveDate,
    to_date: NaiveDate,
) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
    if to_date < from_date {
        return Err(AppError::validation(
            "تاريخ النهاية لا يمكن أن يكون قبل تاريخ البداية",
        ));
    }

    let next_day = to_date
        .checked_add_days(Days::new(1))
        .ok_or_else(|| AppError::validation("تاريخ النهاية خارج النطاق المسموح"))?;

    let start_naive = from_date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Internal("خطأ في حساب بداية اليوم".to_string()))?;
    let end_naive = next_day
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Internal("خطأ في حساب نهاية اليوم".to_string()))?;

    let start_utc = Algiers
        .from_local_datetime(&start_naive)
        .earliest()
        .ok_or_else(|| AppError::Internal("خطأ في تحويل توقيت الجزائر للبداية".to_string()))?
        .with_timezone(&Utc);

    let end_utc = Algiers
        .from_local_datetime(&end_naive)
        .earliest()
        .ok_or_else(|| AppError::Internal("خطأ في تحويل توقيت الجزائر للنهاية".to_string()))?
        .with_timezone(&Utc);

    Ok((start_utc, end_utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algiers_utc_plus_1_half_open_bounds() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let (start, end) = algiers_date_range_to_utc_bounds(d, d).unwrap();
        // Africa/Algiers is UTC+1 year-round (no DST)
        assert_eq!(start.to_rfc3339(), "2026-06-14T23:00:00+00:00");
        assert_eq!(end.to_rfc3339(), "2026-06-15T23:00:00+00:00");
    }

    #[test]
    fn rejects_inverted_date_range() {
        let d1 = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 6, 14).unwrap();
        assert!(algiers_date_range_to_utc_bounds(d1, d2).is_err());
    }
}
