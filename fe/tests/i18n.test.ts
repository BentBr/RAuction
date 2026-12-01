import { describe, expect, it } from 'vitest'

// The areas are merged shallowly in `src/i18n/en/index.ts`, so a top-level key used by two areas
// would silently replace the other area's messages.
const areas = import.meta.glob<{ default: Record<string, unknown> }>('../src/i18n/en/*.ts', { eager: true })

describe('i18n areas', () => {
    it('has areas to check', () => {
        expect(Object.keys(areas).length).toBeGreaterThan(2)
    })

    it('never repeats a top-level key across areas', () => {
        const owners = new Map<string, string>()
        const duplicates: string[] = []
        for (const [path, area] of Object.entries(areas)) {
            if (path.endsWith('/index.ts')) continue
            for (const key of Object.keys(area.default)) {
                const owner = owners.get(key)
                if (owner !== undefined) duplicates.push(`${key} (${owner} and ${path})`)
                owners.set(key, path)
            }
        }
        expect(duplicates).toEqual([])
    })
})

describe('count texts', () => {
    it('use the singular for one and the plural otherwise', async () => {
        const { createAppI18n } = await import('@/i18n')
        const { t } = createAppI18n().global
        expect(t('deals.settings.overDefaultWindow', { days: 1 }, 1)).toBe('Must not exceed the look-back of 1 day')
        expect(t('deals.settings.overDefaultWindow', { days: 14 }, 14)).toBe('Must not exceed the look-back of 14 days')
        expect(t('deals.settings.underDefaultMinDays', { days: 1 }, 1)).toBe(
            'Must not be below the minimum of 1 day with data',
        )
        expect(t('deals.settings.underDefaultMinDays', { days: 0 }, 0)).toBe(
            'Must not be below the minimum of 0 days with data',
        )
    })
})
