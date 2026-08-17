import test from 'node:test'
import assert from 'node:assert/strict'
import { access, readFile, readdir } from 'node:fs/promises'

const distUrl = new URL('../dist/', import.meta.url)

test('build emits a loadable Manifest V3 extension directly in dist', async () => {
  const manifest = JSON.parse(await readFile(new URL('manifest.json', distUrl), 'utf8'))
  const schema = JSON.parse(
    await readFile(new URL('schemas/managed-storage.json', distUrl), 'utf8'),
  )

  assert.equal(manifest.manifest_version, 3)
  assert.equal(manifest.background.service_worker, 'background.js')
  assert.equal(manifest.storage.managed_schema, 'schemas/managed-storage.json')
  assert.equal(schema.properties.blockedPageUrl.type, 'string')
  await access(new URL('background.js', distUrl))
  await access(new URL('schemas/managed-storage.json', distUrl))
})

test('build leaves block-page serving to the feature-gated Rust binary', async () => {
  const manifest = JSON.parse(await readFile(new URL('manifest.json', distUrl), 'utf8'))
  const outputNames = await readdir(distUrl)

  assert.equal(manifest.web_accessible_resources, undefined)
  assert.equal(outputNames.includes('blocked.html'), false)
  assert.equal(outputNames.includes('__tests__'), false)
  assert.equal(outputNames.includes('src'), false)
})
