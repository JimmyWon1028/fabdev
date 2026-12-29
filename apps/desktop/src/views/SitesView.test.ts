import type { Site } from '@fabdev/contracts'
import { createPinia, setActivePinia } from 'pinia'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { afterEach, describe, expect, it } from 'vitest'

import { useAppStore } from '../stores/fabdev'
import { setLanguage, translate } from '../utils/i18n'
import SitesView from './SitesView.vue'

const site: Site = {
  id: 'demo',
  name: 'Demo',
  domain: 'demo.test',
  projectPath: '/Users/dev/Sites/demo',
  documentRoot: '/Users/dev/Sites/demo/public',
  phpVersion: '8.2',
  enabled: true,
  secured: false,
  upstreamResponseTimeoutSeconds: 120
}

afterEach(() => setLanguage('en'))

describe('Site PHP versions', () => {
  it('lists each installed patch and resolves legacy series by Site domain', async () => {
    const pinia = createPinia()
    const store = useAppStore(pinia)
    store.sites = [
      site,
      { ...site, id: 'old', domain: 'old.test', phpVersion: '8.2.33' },
      { ...site, id: 'static', domain: 'static.test', phpVersion: null }
    ]
    store.phpRuntimes = {
      globalVersion: '8.2.37',
      installed: [
        { series: '8.2', version: '8.2.37', active: true, sites: [] },
        { series: '8.2', version: '8.2.35', active: false, sites: [site.domain] },
        { series: '8.2', version: '8.2.33', active: false, sites: ['old.test'] },
        { series: '7.4', version: '7.4.33', active: false, sites: [] }
      ]
    }
    const render = () => renderToString(createSSRApp(SitesView).use(pinia))
    const html = await render()
    for (const { version } of store.phpRuntimes.installed) {
      expect(html.split('<option value="' + version + '">')).toHaveLength(4)
      expect(html).toContain('PHP ' + version)
    }
    expect(html).not.toContain('<option value="8.2">')
    expect(html).toContain('<option value="">-</option>')
    expect(html).toMatch(/<select value="8\.2\.35"[^>]*aria-label="demo.test PHP Runtime"/)
    expect(html).toMatch(/<select value="8\.2\.33"[^>]*aria-label="old.test PHP Runtime"/)
    store.phpRuntimes.installed[0].sites = [site.domain]
    store.phpRuntimes.installed[1].sites = []
    expect(await render()).toMatch(/<select value="8\.2\.37"[^>]*aria-label="demo.test PHP Runtime"/)
  })
})

describe('Sites without LAN sharing', () => {
  it('renders existing Site controls without sharing controls in every language', async () => {
    for (const language of ['en', 'zh-TW', 'zh-CN'] as const) {
      setLanguage(language)
      const pinia = createPinia()
      setActivePinia(pinia)
      const store = useAppStore()
      store.sites = [site, { ...site, id: 'secure', domain: 'secure.test', secured: true }]
      const html = await renderToString(createSSRApp(SitesView).use(pinia))

      expect(html).toContain('demo.test')
      expect(html).toContain('secure.test')
      expect(html).toContain('>HTTPS</span>')
      expect(html).toContain('site-php-select')
      expect(html).toContain(translate('sites.filterHome'))
      expect(html).toContain(translate('sites.filterLinked'))
      expect(html).not.toContain('Web Root')
      expect(html).not.toContain(site.documentRoot)
      expect(html).not.toMatch(/fabDev Connect|Share to LAN|Not shared|>Shared|局網分享|未分享|局网共享|lanShare|value="shared"|is-shared|site-share-address/)
    }
  })

  it('renders an empty Site list without sharing status or filters', async () => {
    const pinia = createPinia()
    const html = await renderToString(createSSRApp(SitesView).use(pinia))

    expect(html).not.toContain('class="site-row"')
    expect(html).not.toContain('value="shared"')
    expect(html).not.toContain('fabDev Connect')
  })
})
