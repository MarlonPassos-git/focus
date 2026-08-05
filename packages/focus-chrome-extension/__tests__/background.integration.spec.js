import test from 'node:test'
import assert from 'node:assert/strict'

import { syncFocusRedirects } from '../src/sync-focus-redirects.js'

test('replaces stale rules with redirects from managed policy', async () => {
  let updateRequest
  const chromeApi = {
    storage: {
      managed: {
        get: async () => ({ blockedReasons: [{ domain: 'youtube.com' }] }),
      },
    },
    runtime: {
      getURL: () => 'chrome-extension://focus-id/',
    },
    declarativeNetRequest: {
      getDynamicRules: async () => [{ id: 99 }],
      updateDynamicRules: async (request) => {
        updateRequest = request
      },
    },
  }

  await syncFocusRedirects(chromeApi)

  assert.deepEqual(updateRequest.removeRuleIds, [99])
  assert.equal(updateRequest.addRules[0].condition.urlFilter, '||youtube.com^')
  assert.equal(
    updateRequest.addRules[0].action.redirect.url,
    'chrome-extension://focus-id/blocked.html?domain=youtube.com',
  )
})
