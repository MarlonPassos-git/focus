import test from 'node:test'
import assert from 'node:assert/strict'
import { access, readFile, readdir } from 'node:fs/promises'

const distUrl = new URL('../dist/', import.meta.url)

test('build emits a loadable Manifest V3 extension directly in dist', async () => {
  const manifest = JSON.parse(await readFile(new URL('manifest.json', distUrl), 'utf8'))

  assert.equal(manifest.manifest_version, 3)
  assert.equal(manifest.background.service_worker, 'background.js')
  assert.equal(manifest.storage.managed_schema, 'schemas/managed-storage.json')
  await access(new URL('background.js', distUrl))
  await access(new URL('schemas/managed-storage.json', distUrl))
})

test('build bundles blocked page assets without source or test directories', async () => {
  const blockedPage = await readFile(new URL('blocked.html', distUrl), 'utf8')
  const outputNames = await readdir(distUrl)
  const assetPaths = [...blockedPage.matchAll(/(?:href|src)="([^"#]+)"/g)]
    .map((match) => match[1])
    .filter((path) => path !== 'about:blank')

  assert.ok(assetPaths.length >= 2)
  await Promise.all(assetPaths.map((path) => access(new URL(path.replace(/^\//, ''), distUrl))))
  assert.equal(outputNames.includes('__tests__'), false)
  assert.equal(outputNames.includes('src'), false)
})
