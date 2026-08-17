import { buildRedirectRules } from './blocking-rules.js'

/**
 * Replace dynamic redirects with current managed Focus state.
 * @example await syncFocusRedirects(fakeChromeApi)
 */
export async function syncFocusRedirects(chromeApi) {
  const managedState = await chromeApi.storage.managed.get(['blockedPageUrl', 'blockedReasons'])
  const currentRules = await chromeApi.declarativeNetRequest.getDynamicRules()
  const addRules = buildRedirectRules(managedState.blockedReasons, managedState.blockedPageUrl)
  await chromeApi.declarativeNetRequest.updateDynamicRules({
    removeRuleIds: currentRules.map((rule) => rule.id),
    addRules,
  })
}
