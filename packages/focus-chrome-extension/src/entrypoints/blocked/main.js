import {
  blockedDomainFromSearch,
  createBlockedPageCopy,
  initializeBlockedPage,
  navigateBack,
  renderBlockedCopy,
} from '../../blocked-page.js'

const domain = blockedDomainFromSearch(location.search)
renderBlockedCopy(document, createBlockedPageCopy(domain, null))
document.querySelector('#back-button').addEventListener('click', () => navigateBack(history, location))

initializeBlockedPage(globalThis.chrome, document, location).catch(() => {
  document.documentElement.dataset.ready = 'error'
})
