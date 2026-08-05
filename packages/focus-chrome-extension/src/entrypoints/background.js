import { defineBackground } from 'wxt/utils/define-background'

import { syncFocusRedirects } from '../sync-focus-redirects.js'

export default defineBackground({
  type: 'module',
  main() {
    const chromeApi = globalThis.chrome
    const synchronize = () => void syncFocusRedirects(chromeApi)
    chromeApi.runtime.onInstalled.addListener(synchronize)
    chromeApi.runtime.onStartup.addListener(synchronize)
    chromeApi.storage.onChanged.addListener((changes, areaName) => {
      if (areaName === 'managed' && changes.blockedReasons) synchronize()
    })
    synchronize()
  },
})
