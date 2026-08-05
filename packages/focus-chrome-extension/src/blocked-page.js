/**
 * Read and validate a blocked domain from the extension-page query string.
 * @example blockedDomainFromSearch('?domain=youtube.com')
 */
export function blockedDomainFromSearch(search) {
  const domain = new URLSearchParams(search).get('domain')?.trim().toLowerCase() ?? ''
  return domain || 'Este site'
}

/**
 * Select managed metadata for the domain shown on the blocked page.
 * @example findBlockedReason('youtube.com', [{ domain: 'youtube.com' }])
 */
export function findBlockedReason(domain, blockedReasons) {
  if (!Array.isArray(blockedReasons)) return null
  return blockedReasons.find((reason) => reason?.domain === domain) ?? null
}

/**
 * Create stable user-facing copy from managed block metadata.
 * @example createBlockedPageCopy('youtube.com', { profileNames: ['work'] })
 */
export function createBlockedPageCopy(domain, reason, locale = 'pt-BR') {
  const profileNames = validProfileNames(reason?.profileNames)
  return {
    title: `${domain} está bloqueado`,
    profileStatus: profileStatusText(profileNames),
    releaseStatus: releaseStatusText(reason?.blockedUntil, locale),
  }
}

/**
 * Load managed state and render it without changing reserved layout tracks.
 * @example await initializeBlockedPage(chrome, document, location)
 */
export async function initializeBlockedPage(chromeApi, documentRef, locationRef) {
  const domain = blockedDomainFromSearch(locationRef.search)
  const managedState = await chromeApi.storage.managed.get('blockedReasons')
  const reason = findBlockedReason(domain, managedState.blockedReasons)
  renderBlockedCopy(documentRef, createBlockedPageCopy(domain, reason))
}

/**
 * Return to the previous page or open a distraction-free blank page.
 * @example navigateBack(history, location)
 */
export function navigateBack(historyRef, locationRef) {
  if (historyRef.length > 1) {
    historyRef.back()
    return
  }
  locationRef.assign('about:blank')
}

/**
 * Render stable blocked-page copy into preallocated layout slots.
 * @example renderBlockedCopy(document, createBlockedPageCopy('youtube.com'))
 */
export function renderBlockedCopy(documentRef, copy) {
  const title = documentRef.querySelector('#blocked-title')
  title.textContent = copy.title
  title.title = copy.title
  documentRef.querySelector('#profile-status').textContent = copy.profileStatus
  documentRef.querySelector('#release-status').textContent = copy.releaseStatus
  documentRef.documentElement.dataset.ready = 'true'
}

function validProfileNames(profileNames) {
  if (!Array.isArray(profileNames)) return []
  return profileNames.filter((name) => typeof name === 'string' && name.trim())
}

function profileStatusText(profileNames) {
  if (!profileNames.length) return 'Perfil Focus ativo'
  const label = profileNames.length === 1 ? 'Perfil' : 'Perfis'
  return `${label} ${profileNames.join(' + ')} ativo${profileNames.length === 1 ? '' : 's'}`
}

function releaseStatusText(blockedUntil, locale) {
  const releaseDate = new Date(blockedUntil ?? '')
  if (Number.isNaN(releaseDate.getTime())) return 'Bloqueio ativo neste período'
  const releaseTime = new Intl.DateTimeFormat(locale, {
    hour: '2-digit',
    minute: '2-digit',
  }).format(releaseDate)
  return `Seu acesso volta às ${releaseTime}`
}
