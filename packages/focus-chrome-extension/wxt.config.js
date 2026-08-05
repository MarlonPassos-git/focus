import { defineConfig } from 'wxt'

const FOCUS_EXTENSION_KEY =
  'MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA3hNu1VWNw0lFoCjaLWvyWEEpjRdLp7W2hF3VgK7gTfbtjknthkNb3D8ORf2/S8dVhBysbAdALGQ3IvxQYDUrDzcfG//NeE58hayi1xtaWhO95KLhCVjXiO6GUarQO208UaBnUGLo6fbpdBRKwVO3z6z8igx79LocQNn2gi6GFI2E/2uOBuJcznZhbXmaTCregCUFi3ayqECbuO2wL+UHyOswPt+sw7SluDQjGphYcbXYef7G346w0RCjJybkCXrnbWXys+Matv7sdLZV/uRKTfLoKKOFL4E45HjYCXyIO3g8ZFaHvHwNjc3EQ6W/wAaAQLu0OpOIWMEomR1vKGRY0wIDAQAB'

export default defineConfig({
  srcDir: 'src',
  outDir: 'dist',
  outDirTemplate: '.',
  manifest: {
    name: 'Focus Block Page',
    description: 'Redirects Focus-managed websites to a local, distraction-free block page.',
    key: FOCUS_EXTENSION_KEY,
    permissions: ['declarativeNetRequest', 'storage'],
    host_permissions: ['<all_urls>'],
    storage: {
      managed_schema: 'schemas/managed-storage.json',
    },
    web_accessible_resources: [
      {
        resources: ['blocked.html'],
        matches: ['<all_urls>'],
      },
    ],
  },
  zip: {
    artifactTemplate: 'focus-chrome-extension-{{version}}.zip',
  },
})
