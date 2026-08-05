use std::collections::BTreeSet;

use anyhow::{bail, Result};

/// Normalize, sort, and deduplicate domains used by blocking backends.
///
/// # Example
/// ```
/// # use focus::domain::normalize_domains;
/// let domains = normalize_domains(&["YouTube.com".into(), "youtube.com".into()]).unwrap();
/// assert_eq!(domains, vec!["youtube.com"]);
/// ```
pub fn normalize_domains(domains: &[String]) -> Result<Vec<String>> {
    let mut normalized = BTreeSet::new();
    for domain in domains {
        normalized.insert(normalize_domain(domain)?);
    }
    Ok(normalized.into_iter().collect())
}

/// Normalize a domain or URL into the host stored in Focus config.
///
/// # Example
/// ```
/// # use focus::domain::normalize_domain;
/// assert_eq!(normalize_domain("https://YouTube.com/watch?v=1").unwrap(), "youtube.com");
/// ```
pub fn normalize_domain(input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        bail!("domain '{input}' is invalid, expected hostname or URL");
    }

    let host = extract_host(trimmed);
    let normalized = trim_port(host).trim_end_matches('.').to_ascii_lowercase();
    validate_domain(&normalized)?;
    Ok(normalized)
}

fn extract_host(input: &str) -> &str {
    let without_scheme = input
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(input);
    without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim()
}

fn trim_port(host: &str) -> &str {
    let Some((name, port)) = host.rsplit_once(':') else {
        return host;
    };
    if host.matches(':').count() != 1 || !port.chars().all(|ch| ch.is_ascii_digit()) {
        return host;
    }
    name
}

fn validate_domain(domain: &str) -> Result<()> {
    let labels: Vec<&str> = domain.split('.').collect();
    if domain.len() > 253 || labels.len() < 2 {
        bail!("domain '{domain}' is invalid, expected labels like example.com");
    }

    for label in labels {
        validate_label(domain, label)?;
    }
    Ok(())
}

fn validate_label(domain: &str, label: &str) -> Result<()> {
    if label.is_empty() || label.len() > 63 {
        bail!("domain '{domain}' is invalid, expected non-empty DNS labels");
    }
    if label.starts_with('-') || label.ends_with('-') {
        bail!("domain '{domain}' is invalid, expected labels without edge hyphens");
    }
    if !label
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    {
        bail!("domain '{domain}' is invalid, expected ASCII letters, digits, '-' or '.'");
    }
    Ok(())
}
