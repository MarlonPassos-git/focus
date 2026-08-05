import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'

test('manifest key and Rust policy share stable extension ID', async () => {
  const manifestUrl = new URL('../dist/manifest.json', import.meta.url)
  const rustPolicyUrl = new URL('../../focus-tui/src/chromium.rs', import.meta.url)
  const manifest = JSON.parse(await readFile(manifestUrl, 'utf8'))
  const extensionId = chromeExtensionId(manifest.key)
  const rustPolicy = await readFile(rustPolicyUrl, 'utf8')

  assert.equal(extensionId, 'bakopikenojlbifnfhhobibnhgjfplme')
  assert.match(rustPolicy, new RegExp(`FOCUS_EXTENSION_ID: &str = "${extensionId}"`))
})

function chromeExtensionId(publicKey) {
  const digest = createHash('sha256').update(Buffer.from(publicKey, 'base64')).digest('hex')
  return [...digest.slice(0, 32)]
    .map((hexCharacter) => String.fromCharCode(97 + Number.parseInt(hexCharacter, 16)))
    .join('')
}
