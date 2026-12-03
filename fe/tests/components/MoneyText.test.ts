import { describe, expect, it } from 'vitest'

import MoneyText from '@/components/common/MoneyText.vue'

import { mountApp } from '../helpers/mount'

async function render(copper: number | null): Promise<string> {
    const { wrapper } = await mountApp(MoneyText, { props: { copper } })
    return wrapper.text()
}

describe('MoneyText', () => {
    it.each([
        [123456, '12g 34s 56c'],
        [5000, '50s 0c'],
        [10000, '1g 0s 0c'],
        [0, '0c'],
        [-150, '-1s 50c'],
        [Number.NaN, '—'],
        [Number.POSITIVE_INFINITY, '—'],
        [null, '—'],
    ])('renders %i copper as %s', async (copper, expected) => {
        expect(await render(copper)).toBe(expected)
    })
})
