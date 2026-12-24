//! The user's clock, and dates and times as the user writes them.

use js_sys::{Array, Intl::DateTimeFormat, Object, Reflect};

use crate::{Date, Time};

/// The date and time where the user is.
pub fn now() -> (Date, Time) {
    let now = js_sys::Date::new_0();
    let small = |number: u32| u8::try_from(number).ok();
    let date = u16::try_from(now.get_full_year())
        .ok()
        .and_then(|year| Date::new(year, small(now.get_month() + 1)?, small(now.get_date())?));
    let time = small(now.get_hours()).and_then(|hour| Time::new(hour, small(now.get_minutes())?));
    (
        date.expect("the clock shows a date"),
        time.expect("the clock shows a time"),
    )
}

pub fn date_text(date: Date) -> String {
    let day = js_sys::Date::new_with_year_month_day(
        u32::from(date.year()),
        i32::from(date.month()) - 1,
        i32::from(date.day()),
    );
    // Otherwise the year 26 would be 1926.
    day.set_full_year(u32::from(date.year()));
    format("dateStyle", "medium", &day)
}

pub fn time_text(time: Time) -> String {
    let (hour, minute) = (i32::from(time.hour()), i32::from(time.minute()));
    // On a day on which no clock is changed.
    let moment = js_sys::Date::new_with_year_month_day_hr_min(2001, 0, 1, hour, minute);
    format("timeStyle", "short", &moment)
}

fn format(option: &str, value: &str, moment: &js_sys::Date) -> String {
    let options = Object::new();
    Reflect::set(&options, &option.into(), &value.into()).expect("the object is new");
    // Without a language, it is the browser's.
    let format = DateTimeFormat::new(&Array::new(), &options).format();
    let text = format.call1(&option.into(), moment);
    text.ok()
        .and_then(|text| text.as_string())
        .expect("the date is valid")
}
