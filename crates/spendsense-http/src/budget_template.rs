//! What repeats in every budget.
use serde::Serialize;
use spendsense_app::budget::*;

/// How an item repeats.
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct RepeatsResponse {
    template_id: i64,
    #[serde(flatten)]
    schedule: ScheduleResponse,
}

impl From<ItemTemplate> for RepeatsResponse {
    fn from(template: ItemTemplate) -> Self {
        Self {
            template_id: template.id,
            schedule: template.schedule.into(),
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ScheduleResponse {
    #[schema(pattern = "^(month|half_month|year)$")]
    every: &'static str,
    day: u8,
    #[schema(required)]
    second_day: Option<u8>,
    #[schema(required)]
    month: Option<u32>,
}

impl From<Schedule> for ScheduleResponse {
    fn from(schedule: Schedule) -> Self {
        Self {
            every: schedule.every(),
            day: schedule.day().day(),
            second_day: schedule.second_day().map(RepeatDay::day),
            month: schedule.month(),
        }
    }
}
