import test from 'node:test'
import assert from 'node:assert/strict'

import { buildRedirectRules, normalizeManagedReasons } from '../src/blocking-rules.js'

test('normalizes managed reasons into unique deterministic domains', () => {
  const reasons = normalizeManagedReasons([
    { domain: 'YouTube.com', profileNames: ['work', 'work'] },
    { domain: 'bad domain' },
    { domain: 'reddit.com', profileNames: ['study'] },
    { domain: 'youtube.com', profileNames: ['deep-work'] },
  ])

  assert.deepEqual(reasons, [
    { domain: 'reddit.com', profileNames: ['study'], blockedUntil: '' },
    { domain: 'youtube.com', profileNames: ['deep-work'], blockedUntil: '' },
  ])
})

test('builds main-frame redirects to bundled extension page', () => {
  const rules = buildRedirectRules(
    [{ domain: 'youtube.com' }],
    'chrome-extension://bakopikenojlbifnfhhobibnhgjfplme',
  )

  assert.equal(rules[0].condition.urlFilter, '||youtube.com^')
  assert.deepEqual(rules[0].condition.resourceTypes, ['main_frame'])
  assert.equal(
    rules[0].action.redirect.url,
    'chrome-extension://bakopikenojlbifnfhhobibnhgjfplme/blocked.html?domain=youtube.com',
  )
})

