use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::config::quiet_hours::{QuietHours, TimeOfDay};

/// When the quiet hours that `now` lies in end, in unix seconds. `None` outside them and when they are off.
///
/// The start and the end are moments, not times of day to compare with, so on the night the clocks go back the quiet
/// hours do not begin a second time when the hour repeats.
pub fn quiet_until(quiet_hours: &QuietHours, now: i64, time_zone: &TimeZone) -> Option<i64> {
    if !quiet_hours.is_on || quiet_hours.from == quiet_hours.to {
        return None;
    }
    let today = Timestamp::from_second(now)
        .ok()?
        .to_zoned_datetime(time_zone.clone())
        .date();
    let start_date = [Some(today), today.yesterday().ok()]
        .into_iter()
        .flatten()
        .find(|date| moment(*date, quiet_hours.from, time_zone).is_some_and(|start| start <= now))?;
    let end_date = if quiet_hours.from < quiet_hours.to {
        start_date
    } else {
        start_date.tomorrow().ok()?
    };
    moment(end_date, quiet_hours.to, time_zone).filter(|end| now < *end)
}

fn moment(date: Date, time_of_day: TimeOfDay, time_zone: &TimeZone) -> Option<i64> {
    date.at(time_of_day.hour(), time_of_day.minute(), 0, 0)
        .to_zoned_datetime(time_zone.clone())
        .ok()
        .map(|zoned| zoned.timestamp().as_second())
}
