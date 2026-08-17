import {
  blockedReasonFromSearch,
  createBlockedPageCopy,
  navigateBack,
  renderBlockedCopy,
} from '/assets/blocked-page.js'

const reason = blockedReasonFromSearch(location.search)
renderBlockedCopy(document, createBlockedPageCopy(reason.domain, reason))
document.querySelector('#back-button').addEventListener('click', () => navigateBack(history, location))
