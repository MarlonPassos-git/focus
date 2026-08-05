const DOMAIN_PATTERN = /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/

/**
 * Normalize managed Focus reasons into deterministic redirect input.
 * @example normalizeManagedReasons([{ domain: 'YouTube.com' }])
 */
export function normalizeManagedReasons(blockedReasons) {
  if (!Array.isArray(blockedReasons)) return []

  const reasonsByDomain = new Map()
  for (const reason of blockedReasons) {
    const normalized = normalizeBlockReason(reason)
    if (normalized) reasonsByDomain.set(normalized.domain, normalized)
  }
  return [...reasonsByDomain.values()].sort((left, right) =>
    left.domain.localeCompare(right.domain),
  )
}

/**
 * Build Manifest V3 redirect rules for Focus-managed domains.
 * @example buildRedirectRules([{ domain: 'youtube.com' }], 'chrome-extension://id')
 */
export function buildRedirectRules(blockedReasons, extensionBaseUrl) {
  const reasons = normalizeManagedReasons(blockedReasons)
  return reasons.map((reason, index) => ({
    id: index + 1,
    priority: 1,
    action: {
      type: 'redirect',
      redirect: {
        url: `${extensionBaseUrl}/blocked.html?domain=${encodeURIComponent(reason.domain)}`,
      },
    },
    condition: {
      urlFilter: `||${reason.domain}^`,
      resourceTypes: ['main_frame'],
    },
  }))
}

function normalizeBlockReason(reason) {
  if (!reason || typeof reason.domain !== 'string') return null

  const domain = reason.domain.trim().toLowerCase()
  if (!DOMAIN_PATTERN.test(domain)) return null
  return {
    domain,
    profileNames: normalizeProfileNames(reason.profileNames),
    blockedUntil: typeof reason.blockedUntil === 'string' ? reason.blockedUntil : '',
  }
}

function normalizeProfileNames(profileNames) {
  if (!Array.isArray(profileNames)) return []
  const validNames = profileNames.filter((name) => typeof name === 'string' && name.trim())
  return [...new Set(validNames.map((name) => name.trim()))].sort()
}

