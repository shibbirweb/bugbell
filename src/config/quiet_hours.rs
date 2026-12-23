use serde::{Deserialize, Serialize};

/// The daily time without notifications, in the user's local time. `from` may be later than `to`: then it lasts over
/// midnight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuietHours {
    pub is_on: bool,
    pub from: TimeOfDay,
    pub to: TimeOfDay,
}

impl Default for QuietHours {
    fn default() -> QuietHours {
        QuietHours {
            is_on: false,
            from: TimeOfDay { hour: 20, minute: 0 },
            to: TimeOfDay { hour: 9, minute: 0 },
        }
    }
}

/// A time on the 24-hour clock, saved as text such as "09:00".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay {
    hour: i8,
    minute: i8,
}

impl TimeOfDay {
    /// Reads "20:00" or "9:05"; `None` for anything else.
    pub fn parse(text: &str) -> Option<TimeOfDay> {
        let (hour_text, minute_text) = text.trim().split_once(':')?;
        let has_only_digits = |part: &str| part.chars().all(|character| character.is_ascii_digit());
        if !has_only_digits(hour_text) || !has_only_digits(minute_text) || minute_text.len() != 2 || hour_text.len() > 2
        {
            return None;
        }
        let hour = hour_text.parse::<i8>().ok().filter(|hour| *hour < 24)?;
        let minute = minute_text.parse::<i8>().ok().filter(|minute| *minute < 60)?;
        Some(TimeOfDay { hour, minute })
    }

    pub fn hour(self) -> i8 {
        self.hour
    }

    pub fn minute(self) -> i8 {
        self.minute
    }
}

impl std::fmt::Display for TimeOfDay {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:02}:{:02}", self.hour, self.minute)
    }
}

impl From<TimeOfDay> for String {
    fn from(time_of_day: TimeOfDay) -> String {
        time_of_day.to_string()
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;

    fn try_from(text: String) -> Result<TimeOfDay, String> {
        TimeOfDay::parse(&text).ok_or_else(|| format!("`{text}` is not a time such as 20:00"))
    }
}
