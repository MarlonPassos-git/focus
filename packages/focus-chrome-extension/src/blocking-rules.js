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
 * @example buildRedirectRules([{ domain: 'youtube.com' }], 'http://127.0.0.1:47891')
 */
export function buildRedirectRules(blockedReasons, blockedPageUrl) {
  const redirectBaseUrl = validBlockedPageUrl(blockedPageUrl)
  if (!redirectBaseUrl) return []

  const reasons = normalizeManagedReasons(blockedReasons)
  return reasons.map((reason, index) => ({
    id: index + 1,
    priority: 1,
    action: {
      type: 'redirect',
      redirect: {
        url: redirectUrlForReason(redirectBaseUrl, reason),
      },
    },
    condition: {
      urlFilter: `||${reason.domain}^`,
      resourceTypes: ['main_frame'],
    },
  }))
}

function validBlockedPageUrl(blockedPageUrl) {
  if (typeof blockedPageUrl !== 'string') return null
  try {
    const url = new URL(blockedPageUrl)
    if (url.protocol !== 'http:' || !isLoopbackHostname(url.hostname)) return null
    if (url.username || url.password || url.search || url.hash) return null
    return url
  } catch {
    return null
  }
}

function isLoopbackHostname(hostname) {
  if (hostname === 'localhost' || hostname === '[::1]') return true
  const octets = hostname.split('.')
  return octets.length === 4 && octets[0] === '127' && octets.every(isIpv4Octet)
}

function isIpv4Octet(octet) {
  if (!/^\d{1,3}$/.test(octet)) return false
  return Number(octet) <= 255
}

function redirectUrlForReason(baseUrl, reason) {
  const url = new URL('/blocked', baseUrl)
  url.searchParams.set('domain', reason.domain)
  for (const profileName of reason.profileNames) url.searchParams.append('profile', profileName)
  if (reason.blockedUntil) url.searchParams.set('until', reason.blockedUntil)
  return url.href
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
