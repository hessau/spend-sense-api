//! When a card closes and when its payment is due.
//! SQL and the frontend still hold copies; docs/exec-plans/active/due-rule-domain.md tracks their removal.
use bigdecimal::{BigDecimal, Zero};
use chrono::{Datelike, Days, Months, NaiveDate};

/// The closing day, due rule or date does not describe a valid billing calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidBilling;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DueRule {
    DaysAfterClose { days: u16 },
    DayOfMonth { day: u8, month_offset: u8 },
}

impl DueRule {
    pub fn validate(&self, closing_day: u8) -> Result<(), InvalidBilling> {
        let valid = (1..=31).contains(&closing_day)
            && match *self {
                Self::DaysAfterClose { days } => (1..=90).contains(&days),
                Self::DayOfMonth { day, month_offset } => {
                    (1..=31).contains(&day)
                        && (month_offset == 1
                            || (month_offset == 0 && closing_day <= 27 && day > closing_day))
                }
            };
        if valid { Ok(()) } else { Err(InvalidBilling) }
    }

    pub fn due_date(&self, close: NaiveDate) -> Result<NaiveDate, InvalidBilling> {
        self.validate(close.day() as u8)?;
        let due = match *self {
            Self::DaysAfterClose { days } => close.checked_add_days(Days::new(u64::from(days))),
            Self::DayOfMonth { day, month_offset } => close
                .with_day(1)
                .and_then(|m| m.checked_add_months(Months::new(u32::from(month_offset))))
                .and_then(|m| closing_in_month(m, day).ok()),
        }
        .ok_or(InvalidBilling)?;
        if due <= close {
            return Err(InvalidBilling);
        }
        Ok(due)
    }
}

pub fn monthly_date(anchor: NaiveDate, offset: u32) -> Result<NaiveDate, InvalidBilling> {
    anchor
        .checked_add_months(Months::new(offset))
        .ok_or(InvalidBilling)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    pub period_start: NaiveDate,
    pub period_end_exclusive: NaiveDate,
    pub closing_date: NaiveDate,
    pub due_date: NaiveDate,
}

/// The given day in that month, or the month's last day when the month is shorter.
pub fn closing_in_month(month: NaiveDate, day: u8) -> Result<NaiveDate, InvalidBilling> {
    (1..=u32::from(day))
        .rev()
        .find_map(|d| NaiveDate::from_ymd_opt(month.year(), month.month(), d))
        .ok_or(InvalidBilling)
}

impl BillingPeriod {
    /// The adapter supplies the date in the validated card timezone.
    pub fn containing(
        local_date: NaiveDate,
        closing_day: u8,
        due_rule: &DueRule,
    ) -> Result<Self, InvalidBilling> {
        due_rule.validate(closing_day)?;
        let mut month = local_date.with_day(1).ok_or(InvalidBilling)?;
        let mut closing_date = closing_in_month(month, closing_day)?;
        if local_date > closing_date {
            month = monthly_date(month, 1)?;
            closing_date = closing_in_month(month, closing_day)?;
        }
        let previous_month = month
            .checked_sub_months(Months::new(1))
            .ok_or(InvalidBilling)?;
        let previous_close = closing_in_month(previous_month, closing_day)?;
        Ok(Self {
            period_start: previous_close
                .checked_add_days(Days::new(1))
                .ok_or(InvalidBilling)?,
            period_end_exclusive: closing_date
                .checked_add_days(Days::new(1))
                .ok_or(InvalidBilling)?,
            closing_date,
            due_date: due_rule.due_date(closing_date)?,
        })
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        self.period_start <= date && date < self.period_end_exclusive
    }

    pub fn is_overdue(&self, local_today: NaiveDate, remaining: &BigDecimal) -> bool {
        local_today > self.due_date && remaining > &BigDecimal::zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn money(s: &str) -> BigDecimal {
        s.parse().unwrap()
    }

    #[test]
    fn original_anchor_survives_short_months_and_leap_years() {
        let anchor = date("2027-01-31");
        assert_eq!(monthly_date(anchor, 1).unwrap(), date("2027-02-28"));
        assert_eq!(monthly_date(anchor, 2).unwrap(), date("2027-03-31"));
        assert_eq!(
            monthly_date(date("2028-01-31"), 1).unwrap(),
            date("2028-02-29")
        );
        assert!(monthly_date(NaiveDate::MAX, 1).is_err());
    }

    #[test]
    fn late_closing_days_use_the_end_of_short_months() {
        for closing_day in 28..=31 {
            for month in 1..=12 {
                let first = NaiveDate::from_ymd_opt(2028, month, 1).unwrap();
                let period = BillingPeriod::containing(
                    first,
                    closing_day,
                    &DueRule::DaysAfterClose { days: 20 },
                )
                .unwrap();
                let close = closing_in_month(first, closing_day).unwrap();
                assert_eq!(period.closing_date, close);
                assert_eq!(period.due_date, close + Days::new(20));
            }
        }
    }

    #[test]
    fn billing_periods_include_close_day_and_cross_years() {
        let p = BillingPeriod::containing(
            date("2026-11-20"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(p.period_start, date("2026-10-21"));
        assert_eq!(p.period_end_exclusive, date("2026-11-21"));
        assert_eq!(p.due_date, date("2026-12-10"));
        assert!(p.contains(date("2026-11-20")));
        assert!(!p.contains(date("2026-11-21")));
        let next = BillingPeriod::containing(
            date("2026-11-21"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(next.period_start, p.period_end_exclusive);
        let feb = BillingPeriod::containing(
            date("2028-02-29"),
            31,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(feb.closing_date, date("2028-02-29"));
        assert_eq!(feb.period_start, date("2028-02-01"));
        let year = BillingPeriod::containing(
            date("2026-12-25"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(year.closing_date, date("2027-01-20"));
        for (day, due) in [(0, 20), (32, 20), (20, 0), (20, 91)] {
            assert!(
                BillingPeriod::containing(
                    date("2026-11-13"),
                    day,
                    &DueRule::DaysAfterClose { days: due }
                )
                .is_err()
            );
        }
    }

    #[test]
    fn overdue_requires_positive_remainder_after_due_date() {
        let p = BillingPeriod::containing(
            date("2026-11-13"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert!(!p.is_overdue(date("2026-12-10"), &money("1")));
        assert!(p.is_overdue(date("2026-12-11"), &money("1")));
        assert!(!p.is_overdue(date("2026-12-11"), &money("0")));
    }

    #[test]
    fn fixed_monthly_due_rules_clamp_and_recover_without_changing_period_membership() {
        let rule = DueRule::DayOfMonth {
            day: 31,
            month_offset: 1,
        };
        for (closing, expected) in [
            ("2027-01-20", "2027-02-28"),
            ("2028-01-20", "2028-02-29"),
            ("2027-02-20", "2027-03-31"),
            ("2026-12-20", "2027-01-31"),
        ] {
            let fixed = BillingPeriod::containing(date(closing), 20, &rule).unwrap();
            let old =
                BillingPeriod::containing(date(closing), 20, &DueRule::DaysAfterClose { days: 15 })
                    .unwrap();
            assert_eq!(fixed.due_date, date(expected));
            assert_eq!(
                (fixed.period_start, fixed.period_end_exclusive),
                (old.period_start, old.period_end_exclusive)
            );
        }
        assert_eq!(
            DueRule::DayOfMonth {
                day: 20,
                month_offset: 0
            }
            .due_date(date("2027-02-05"))
            .unwrap(),
            date("2027-02-20")
        );
        for (closing, day, month_offset) in [
            (28, 31, 0),
            (20, 20, 0),
            (20, 19, 0),
            (5, 0, 1),
            (5, 32, 1),
            (5, 20, 2),
        ] {
            assert!(
                DueRule::DayOfMonth { day, month_offset }
                    .validate(closing)
                    .is_err()
            );
        }
        assert!(rule.due_date(NaiveDate::MAX).is_err());
    }
}
