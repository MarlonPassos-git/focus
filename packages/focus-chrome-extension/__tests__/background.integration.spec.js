import test from 'node:test'
import assert from 'node:assert/strict'

import { syncFocusRedirects } from '../src/sync-focus-redirects.js'

test('replaces stale rules with redirects from managed policy', async () => {
  let updateRequest
  const chromeApi = {
    storage: {
      managed: {
        get: async () => ({
          blockedPageUrl: 'http://127.0.0.1:47891',
          blockedReasons: [{ domain: 'youtube.com' }],
        }),
      },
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
    'http://127.0.0.1:47891/blocked?domain=youtube.com',
  )
})

test('removes stale redirects when local server URL is unavailable', async () => {
  let updateRequest
  const chromeApi = {
    storage: { managed: { get: async () => ({ blockedReasons: [{ domain: 'youtube.com' }] }) } },
    declarativeNetRequest: {
      getDynamicRules: async () => [{ id: 3 }],
      updateDynamicRules: async (request) => (updateRequest = request),
    },
  }

  await syncFocusRedirects(chromeApi)

  assert.deepEqual(updateRequest, { removeRuleIds: [3], addRules: [] })
})
