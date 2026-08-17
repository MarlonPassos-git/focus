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

test('builds main-frame redirects with display metadata for localhost', () => {
  const rules = buildRedirectRules(
    [{
      domain: 'youtube.com',
      profileNames: ['work', 'deep work'],
      blockedUntil: '2026-08-17T22:00:00Z',
    }],
    'http://127.0.0.1:47891',
  )

  assert.equal(rules[0].condition.urlFilter, '||youtube.com^')
  assert.deepEqual(rules[0].condition.resourceTypes, ['main_frame'])
  assert.equal(
    rules[0].action.redirect.url,
    'http://127.0.0.1:47891/blocked?domain=youtube.com&profile=deep+work&profile=work&until=2026-08-17T22%3A00%3A00Z',
  )
})

test('removes redirects when managed block-page URL is missing or unsafe', () => {
  assert.deepEqual(buildRedirectRules([{ domain: 'youtube.com' }], undefined), [])
  assert.deepEqual(buildRedirectRules([{ domain: 'youtube.com' }], 'http://example.com'), [])
  assert.deepEqual(buildRedirectRules([{ domain: 'youtube.com' }], 'http://127.evil.com'), [])
})
