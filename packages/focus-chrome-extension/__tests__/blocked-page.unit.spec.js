import test from 'node:test'
import assert from 'node:assert/strict'

import {
  blockedDomainFromSearch,
  createBlockedPageCopy,
  findBlockedReason,
  initializeBlockedPage,
  navigateBack,
  renderBlockedCopy,
} from '../src/blocked-page.js'

test('reads blocked domain from page query string', () => {
  assert.equal(blockedDomainFromSearch('?domain=YouTube.com'), 'youtube.com')
  assert.equal(blockedDomainFromSearch(''), 'Este site')
})

test('selects metadata only for current blocked domain', () => {
  const reasons = [{ domain: 'reddit.com' }, { domain: 'youtube.com' }]
  assert.deepEqual(findBlockedReason('youtube.com', reasons), reasons[1])
  assert.equal(findBlockedReason('x.com', reasons), null)
})

test('creates profile and release copy for blocked page', () => {
  const copy = createBlockedPageCopy('youtube.com', {
    profileNames: ['work'],
    blockedUntil: '2026-07-17T18:00:00',
  })

  assert.equal(copy.title, 'youtube.com está bloqueado')
  assert.equal(copy.profileStatus, 'Perfil work ativo')
  assert.match(copy.releaseStatus, /^Seu acesso volta às 18:00$/)
})

test('keeps fallback release copy compact before managed state arrives', () => {
  const copy = createBlockedPageCopy('youtube.com', null)

  assert.equal(copy.releaseStatus, 'Bloqueio ativo neste período')
})

test('renders managed state into reserved page slots', async () => {
  const elements = fakeBlockedPageElements()
  const documentRef = fakeDocument(elements)
  const chromeApi = {
    storage: {
      managed: {
        get: async () => ({
          blockedReasons: [{ domain: 'youtube.com', profileNames: ['work'] }],
        }),
      },
    },
  }

  await initializeBlockedPage(chromeApi, documentRef, { search: '?domain=youtube.com' })

  assert.equal(elements.title.textContent, 'youtube.com está bloqueado')
  assert.equal(elements.profile.textContent, 'Perfil work ativo')
  assert.equal(documentRef.documentElement.dataset.ready, 'true')
})

test('renders fallback copy without replacing reserved elements', () => {
  const elements = fakeBlockedPageElements()
  const documentRef = fakeDocument(elements)

  renderBlockedCopy(documentRef, createBlockedPageCopy('reddit.com', null))

  assert.equal(elements.title.textContent, 'reddit.com está bloqueado')
  assert.equal(elements.profile.textContent, 'Perfil Focus ativo')
  assert.equal(documentRef.documentElement.dataset.ready, 'true')
})

test('returns to previous page when navigation history exists', () => {
  let wentBack = false
  navigateBack(
    { length: 2, back: () => (wentBack = true) },
    { assign: () => assert.fail('blank fallback should not be used') },
  )

  assert.equal(wentBack, true)
})

function fakeBlockedPageElements() {
  return {
    title: { textContent: '', title: '' },
    profile: { textContent: '' },
    release: { textContent: '' },
  }
}

function fakeDocument(elements) {
  const selectors = new Map([
    ['#blocked-title', elements.title],
    ['#profile-status', elements.profile],
    ['#release-status', elements.release],
  ])
  return {
    documentElement: { dataset: {} },
    querySelector: (selector) => selectors.get(selector),
  }
}
