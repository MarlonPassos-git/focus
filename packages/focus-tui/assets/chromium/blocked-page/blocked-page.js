/**
 * Read display-only block metadata from the localhost page query string.
 * @example blockedReasonFromSearch('?domain=youtube.com&profile=work')
 */
export function blockedReasonFromSearch(search) {
  const parameters = new URLSearchParams(search)
  const domain = parameters.get('domain')?.trim().toLowerCase() ?? ''
  return {
    domain: domain || 'Este site',
    profileNames: parameters.getAll('profile'),
    blockedUntil: parameters.get('until') ?? '',
  }
}

/**
 * Create stable user-facing copy from URL metadata.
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
 * Render block copy into preallocated layout slots.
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
