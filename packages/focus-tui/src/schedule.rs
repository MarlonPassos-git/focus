use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Datelike, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;

use crate::{
    domain::normalize_domain,
    model::{FocusConfig, Schedule},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveProfile {
    pub name: String,
    pub domains: Vec<String>,
    pub blocked_until: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDomainBlock {
    pub domain: String,
    pub profile_names: Vec<String>,
    pub blocked_until: DateTime<Utc>,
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
    Ok(active_domain_blocks(config, now_utc)?
        .into_iter()
        .map(|active| active.domain)
        .collect())
}

/// Aggregate active schedule sources for every normalized domain.
///
/// # Example
/// ```
/// # use chrono::TimeZone;
/// # use focus::{model::FocusConfig, schedule::active_domain_blocks};
/// let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
/// let blocks = active_domain_blocks(&FocusConfig::default(), now).unwrap();
/// assert!(blocks.iter().any(|block| block.domain == "youtube.com"));
/// ```
pub fn active_domain_blocks(
    config: &FocusConfig,
    now_utc: DateTime<Utc>,
) -> Result<Vec<ActiveDomainBlock>> {
    let profiles = active_profiles(config, now_utc)?;
    aggregate_active_domain_blocks(&profiles)
}

pub(crate) fn aggregate_active_domain_blocks(
    profiles: &[ActiveProfile],
) -> Result<Vec<ActiveDomainBlock>> {
    let mut domains = BTreeMap::new();
    for profile in profiles {
        add_profile_domains(&mut domains, profile)?;
    }
    Ok(domains.into_values().collect())
}

fn add_profile_domains(
    domains: &mut BTreeMap<String, ActiveDomainBlock>,
    profile: &ActiveProfile,
) -> Result<()> {
    for domain in &profile.domains {
        add_profile_domain(domains, profile, domain)?;
    }
    Ok(())
}

fn add_profile_domain(
    domains: &mut BTreeMap<String, ActiveDomainBlock>,
    profile: &ActiveProfile,
    domain: &str,
) -> Result<()> {
    let domain = normalize_domain(domain)?;
    let block = domains
        .entry(domain.clone())
        .or_insert_with(|| ActiveDomainBlock {
            domain,
            profile_names: Vec::new(),
            blocked_until: profile.blocked_until,
        });
    block.profile_names.push(profile.name.clone());
    block.profile_names.sort();
    block.profile_names.dedup();
    block.blocked_until = block.blocked_until.max(profile.blocked_until);
    Ok(())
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
        if !profile.enabled {
            continue;
        }
        let blocked_until = active_profile_end(profile, now)?;
        if blocked_until.is_none() {
            continue;
        }
        active.push(ActiveProfile {
            name: name.clone(),
            domains: profile.domains.clone(),
            blocked_until: blocked_until.expect("active profile end checked above"),
        });
    }
    Ok(active)
}

fn active_profile_end(
    profile: &crate::model::Profile,
    now: DateTime<Tz>,
) -> Result<Option<DateTime<Utc>>> {
    let mut latest_end = None;
    for schedule in &profile.schedules {
        latest_end = latest_end.max(matching_schedule_end(schedule, now)?);
    }
    Ok(latest_end)
}

fn matching_schedule_end(schedule: &Schedule, now: DateTime<Tz>) -> Result<Option<DateTime<Utc>>> {
    if !schedule_matches(schedule, now)? {
        return Ok(None);
    }
    let start = parse_time(&schedule.start)?;
    let end = parse_time(&schedule.end)?;
    let end_date = blocking_end_date(now.date_naive(), now.time(), start, end)?;
    resolve_local_end(now.timezone(), end_date, end).map(Some)
}

fn blocking_end_date(
    current_date: NaiveDate,
    current_time: NaiveTime,
    start: NaiveTime,
    end: NaiveTime,
) -> Result<NaiveDate> {
    if start < end || current_time < end {
        return Ok(current_date);
    }
    current_date.succ_opt().with_context(|| {
        format!("date '{current_date}' cannot advance, expected valid overnight schedule end")
    })
}

fn resolve_local_end(timezone: Tz, date: NaiveDate, time: NaiveTime) -> Result<DateTime<Utc>> {
    let local_end = date.and_time(time);
    let resolved = match timezone.from_local_datetime(&local_end) {
        LocalResult::Single(value) => value,
        LocalResult::Ambiguous(_, latest) => latest,
        LocalResult::None => bail!(
            "schedule end '{local_end}' is invalid in timezone '{timezone}', expected resolvable local time"
        ),
    };
    Ok(resolved.with_timezone(&Utc))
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
