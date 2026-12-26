//! When a card closes and when its payment is due.
//! This is the only home of that rule: the database and the frontend do not repeat it.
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
    /// What `validate` accepts, in words for the person filling in the form. Keep the two in step.
    pub const REQUIREMENT: &str = "Use 1 to 90 days after closing, or a payment day that falls after closing in every month, including February";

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

/// A closing date and the payment date that follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingCycle {
    pub closing_date: NaiveDate,
    pub due_date: NaiveDate,
}

/// Consecutive cycles that start with this closing date. Its day repeats each month.
pub fn upcoming_cycles(
    first_close: NaiveDate,
    due_rule: &DueRule,
    count: u32,
) -> Result<Vec<BillingCycle>, InvalidBilling> {
    let closing_day = first_close.day() as u8;
    due_rule.validate(closing_day)?;
    let first_month = first_close.with_day(1).ok_or(InvalidBilling)?;
    (0..count)
        .map(|offset| {
            let closing_date = closing_in_month(monthly_date(first_month, offset)?, closing_day)?;
            Ok(BillingCycle {
                closing_date,
                due_date: due_rule.due_date(closing_date)?,
            })
        })
        .collect()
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

    #[test]
    fn upcoming_cycles_clamp_short_months_and_recover_the_closing_day() {
        let cycles = |close, rule| {
            upcoming_cycles(date(close), &rule, 3).map(|cycles| {
                cycles
                    .iter()
                    .map(|c| (c.closing_date.to_string(), c.due_date.to_string()))
                    .collect::<Vec<_>>()
            })
        };
        let expected = |dates: [(&str, &str); 3]| {
            Ok(dates.map(|(c, d)| (c.to_owned(), d.to_owned())).to_vec())
        };
        assert_eq!(
            cycles("2027-01-31", DueRule::DaysAfterClose { days: 20 }),
            expected([
                ("2027-01-31", "2027-02-20"),
                ("2027-02-28", "2027-03-20"),
                ("2027-03-31", "2027-04-20"),
            ])
        );
        let last_day = DueRule::DayOfMonth {
            day: 31,
            month_offset: 1,
        };
        assert_eq!(
            cycles("2027-12-20", last_day),
            expected([
                ("2027-12-20", "2028-01-31"),
                ("2028-01-20", "2028-02-29"),
                ("2028-02-20", "2028-03-31"),
            ])
        );
        assert!(cycles("2027-01-20", DueRule::DaysAfterClose { days: 91 }).is_err());
        assert!(upcoming_cycles(NaiveDate::MAX, &DueRule::DaysAfterClose { days: 1 }, 3).is_err());
    }

    /// Checks every day of a normal year and a leap year against what the rule promises.
    #[test]
    fn periods_and_due_dates_hold_for_every_day_and_schedule() {
        let last_day = |d: NaiveDate| {
            let next = monthly_date(d.with_day(1).unwrap(), 1).unwrap();
            next.pred_opt().unwrap().day()
        };
        for closing_day in [1, 5, 20, 27, 28, 29, 30, 31] {
            for rule in [
                DueRule::DaysAfterClose { days: 1 },
                DueRule::DaysAfterClose { days: 90 },
                DueRule::DayOfMonth {
                    day: 5,
                    month_offset: 1,
                },
                DueRule::DayOfMonth {
                    day: 31,
                    month_offset: 1,
                },
                DueRule::DayOfMonth {
                    day: 31,
                    month_offset: 0,
                },
            ] {
                if rule.validate(closing_day).is_err() {
                    continue;
                }
                let mut previous: Option<BillingPeriod> = None;
                for day in date("2027-01-01").iter_days().take(731) {
                    let label = format!("{day}, closing day {closing_day}, {rule:?}");
                    let p = BillingPeriod::containing(day, closing_day, &rule).unwrap();
                    assert!(p.contains(day), "{label}");
                    let close = p.closing_date;
                    assert_eq!(p.period_end_exclusive, close.succ_opt().unwrap(), "{label}");
                    // It closes on the chosen day, or on the last day of a shorter month.
                    let expected = u32::from(closing_day).min(last_day(close));
                    assert_eq!(close.day(), expected, "{label}");
                    // Each day continues the same period or starts the one right after it.
                    if let Some(before) = previous.filter(|before| *before != p) {
                        assert_eq!(p.period_start, before.period_end_exclusive, "{label}");
                        assert_eq!(p.period_start, day, "{label}");
                    }
                    match rule {
                        DueRule::DaysAfterClose { days } => {
                            assert_eq!((p.due_date - close).num_days(), i64::from(days), "{label}");
                        }
                        DueRule::DayOfMonth { day, month_offset } => {
                            let month = |d: NaiveDate| d.year() * 12 + d.month() as i32;
                            let months = month(p.due_date) - month(close);
                            assert_eq!(months, i32::from(month_offset), "{label}");
                            let expected = u32::from(day).min(last_day(p.due_date));
                            assert_eq!(p.due_date.day(), expected, "{label}");
                        }
                    }
                    assert!(p.due_date > close, "{label}");
                    previous = Some(p);
                }
            }
        }
    }
}
