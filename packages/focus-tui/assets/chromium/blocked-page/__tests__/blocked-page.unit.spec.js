import test from 'node:test'
import assert from 'node:assert/strict'

import {
  blockedReasonFromSearch,
  createBlockedPageCopy,
  navigateBack,
  renderBlockedCopy,
} from '../blocked-page.js'

test('reads all display metadata from localhost query string', () => {
  const reason = blockedReasonFromSearch(
    '?domain=YouTube.com&profile=work&profile=deep+work&until=2026-08-17T22%3A00%3A00Z',
  )

  assert.deepEqual(reason, {
    domain: 'youtube.com',
    profileNames: ['work', 'deep work'],
    blockedUntil: '2026-08-17T22:00:00Z',
  })
})

test('uses compact fallback metadata for direct localhost navigation', () => {
  assert.deepEqual(blockedReasonFromSearch(''), {
    domain: 'Este site',
    profileNames: [],
    blockedUntil: '',
  })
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

test('renders URL copy into reserved page slots', () => {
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

test('opens blank page when no previous navigation exists', () => {
  let destination
  navigateBack({ length: 1, back: () => assert.fail('history should not be used') }, {
    assign: (url) => (destination = url),
  })

  assert.equal(destination, 'about:blank')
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
