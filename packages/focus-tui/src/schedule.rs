use std::collections::BTreeSet;

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Datelike, NaiveTime, Utc, Weekday};
use chrono_tz::Tz;

use crate::{
    domain::normalize_domain,
    model::{FocusConfig, Schedule},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveProfile {
    pub name: String,
    pub domains: Vec<String>,
}

/// Return domains from enabled profiles active at a UTC instant.
///
/// # Example
/// ```
/// # use chrono::TimeZone;
/// # use focus::{model::FocusConfig, schedule::active_domains};
/// let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
/// assert!(!active_domains(&FocusConfig::default(), now).unwrap().is_empty());
/// ```
pub fn active_domains(config: &FocusConfig, now_utc: DateTime<Utc>) -> Result<Vec<String>> {
    let mut domains = BTreeSet::new();
    for profile in active_profiles(config, now_utc)? {
        for domain in profile.domains {
            domains.insert(normalize_domain(&domain)?);
        }
    }
    Ok(domains.into_iter().collect())
}

/// Return enabled profiles active at a UTC instant.
///
/// # Example
/// ```
/// # use chrono::TimeZone;
/// # use focus::{model::FocusConfig, schedule::active_profiles};
/// let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
/// assert_eq!(active_profiles(&FocusConfig::default(), now).unwrap()[0].name, "work");
/// ```
pub fn active_profiles(config: &FocusConfig, now_utc: DateTime<Utc>) -> Result<Vec<ActiveProfile>> {
    let tz: Tz = config.timezone.parse().with_context(|| {
        format!(
            "timezone '{}' is invalid, expected IANA timezone",
            config.timezone
        )
    })?;
    let now = now_utc.with_timezone(&tz);
    let mut active = Vec::new();

    for (name, profile) in &config.profiles {
        if profile.enabled
            && profile
                .schedules
                .iter()
                .any(|item| schedule_matches(item, now).unwrap_or(false))
        {
            active.push(ActiveProfile {
                name: name.clone(),
                domains: profile.domains.clone(),
            });
        }
    }
    Ok(active)
}

/// Check whether a schedule matches a local datetime.
///
/// # Example
/// ```
/// # use chrono::TimeZone;
/// # use focus::{model::Schedule, schedule::schedule_matches};
/// let schedule = Schedule::new(vec!["Thu".into()], "09:00", "12:00");
/// let now = chrono_tz::America::Sao_Paulo.with_ymd_and_hms(2026, 7, 2, 10, 0, 0).unwrap();
/// assert!(schedule_matches(&schedule, now).unwrap());
/// ```
pub fn schedule_matches<TzKind: chrono::TimeZone>(
    schedule: &Schedule,
    now: DateTime<TzKind>,
) -> Result<bool> {
    let start = parse_time(&schedule.start)?;
    let end = parse_time(&schedule.end)?;
    if start == end {
        bail!(
            "schedule '{}-{}' is invalid, expected different start/end",
            schedule.start,
            schedule.end
        );
    }

    let days = parse_days(&schedule.days)?;
    Ok(time_window_matches(
        &days,
        start,
        end,
        now.weekday(),
        now.time(),
    ))
}

/// Parse duration input used by manual focus sessions.
///
/// # Example
/// ```
/// # use focus::schedule::parse_duration;
/// assert_eq!(parse_duration("15m").unwrap().as_secs(), 900);
/// ```
pub fn parse_duration(value: &str) -> Result<std::time::Duration> {
    let unit = value.chars().last().unwrap_or_default();
    let amount = value
        .trim_end_matches(unit)
        .parse::<u64>()
        .with_context(|| {
            format!("duration '{value}' is invalid, expected number plus s, m or h")
        })?;
    match unit {
        's' => Ok(std::time::Duration::from_secs(amount)),
        'm' => Ok(std::time::Duration::from_secs(amount * 60)),
        'h' => Ok(std::time::Duration::from_secs(amount * 60 * 60)),
        _ => bail!("duration '{value}' is invalid, expected suffix s, m or h"),
    }
}

fn time_window_matches(
    days: &[Weekday],
    start: NaiveTime,
    end: NaiveTime,
    day: Weekday,
    time: NaiveTime,
) -> bool {
    if start < end {
        return days.contains(&day) && time >= start && time < end;
    }
    if time >= start {
        return days.contains(&day);
    }
    time < end && days.contains(&previous_weekday(day))
}

fn parse_days(values: &[String]) -> Result<Vec<Weekday>> {
    let mut days = Vec::new();
    for value in values {
        for day in expand_day_token(value)? {
            if !days.contains(&day) {
                days.push(day);
            }
        }
    }
    Ok(days)
}

fn expand_day_token(value: &str) -> Result<Vec<Weekday>> {
    if let Some((start, end)) = value.split_once("..").or_else(|| value.split_once('-')) {
        return expand_day_range(parse_weekday(start)?, parse_weekday(end)?);
    }
    Ok(vec![parse_weekday(value)?])
}

fn expand_day_range(start: Weekday, end: Weekday) -> Result<Vec<Weekday>> {
    let mut days = vec![start];
    let mut current = start;
    while current != end {
        current = next_weekday(current);
        days.push(current);
        if days.len() > 7 {
            bail!("day range '{start:?}..{end:?}' is invalid, expected weekly range");
        }
    }
    Ok(days)
}

fn parse_weekday(value: &str) -> Result<Weekday> {
    match value.trim().to_ascii_lowercase().as_str() {
        "mon" | "monday" => Ok(Weekday::Mon),
        "tue" | "tuesday" => Ok(Weekday::Tue),
        "wed" | "wednesday" => Ok(Weekday::Wed),
        "thu" | "thursday" => Ok(Weekday::Thu),
        "fri" | "friday" => Ok(Weekday::Fri),
        "sat" | "saturday" => Ok(Weekday::Sat),
        "sun" | "sunday" => Ok(Weekday::Sun),
        _ => bail!("weekday '{value}' is invalid, expected Mon..Sun"),
    }
}

fn parse_time(value: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .with_context(|| format!("time '{value}' is invalid, expected HH:MM"))
}

fn next_weekday(day: Weekday) -> Weekday {
    match day {
        Weekday::Mon => Weekday::Tue,
        Weekday::Tue => Weekday::Wed,
        Weekday::Wed => Weekday::Thu,
        Weekday::Thu => Weekday::Fri,
        Weekday::Fri => Weekday::Sat,
        Weekday::Sat => Weekday::Sun,
        Weekday::Sun => Weekday::Mon,
    }
}

fn previous_weekday(day: Weekday) -> Weekday {
    match day {
        Weekday::Mon => Weekday::Sun,
        Weekday::Tue => Weekday::Mon,
        Weekday::Wed => Weekday::Tue,
        Weekday::Thu => Weekday::Wed,
        Weekday::Fri => Weekday::Thu,
        Weekday::Sat => Weekday::Fri,
        Weekday::Sun => Weekday::Sat,
    }
}
