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
