import { buildRedirectRules } from './blocking-rules.js'

/**
 * Replace dynamic redirects with current managed Focus state.
 * @example await syncFocusRedirects(fakeChromeApi)
 */
export async function syncFocusRedirects(chromeApi) {
  const managedState = await chromeApi.storage.managed.get('blockedReasons')
  const currentRules = await chromeApi.declarativeNetRequest.getDynamicRules()
  const extensionBaseUrl = chromeApi.runtime.getURL('').replace(/\/$/, '')
  const addRules = buildRedirectRules(managedState.blockedReasons, extensionBaseUrl)
  await chromeApi.declarativeNetRequest.updateDynamicRules({
    removeRuleIds: currentRules.map((rule) => rule.id),
    addRules,
  })
}
