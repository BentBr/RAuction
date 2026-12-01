import { describe, expect, it } from 'vitest'

import { usePagination } from '@/composables/usePagination'

import { useComposable } from '../helpers/setup-composable'

describe('usePagination', () => {
    it('defaults to the first page of 50', async () => {
        const { result } = await useComposable(usePagination, '/scans')
        expect(result.page.value).toBe(1)
        expect(result.size.value).toBe(50)
    })

    it('reads page and size from the URL', async () => {
        const { result } = await useComposable(usePagination, '/scans?page=3&size=25')
        expect(result.page.value).toBe(3)
        expect(result.size.value).toBe(25)
    })

    it('writes the page to the URL and keeps other parameters', async () => {
        const { result, router } = await useComposable(usePagination, '/scans?status=failed')
        await result.setPage(4)
        expect(router.currentRoute.value.query).toEqual({ status: 'failed', page: '4' })
        await result.setPage(1)
        expect(router.currentRoute.value.query).toEqual({ status: 'failed' })
    })

    it('restarts at the first page when the size changes', async () => {
        const { result, router } = await useComposable(usePagination, '/scans?page=3')
        await result.setSize(100)
        expect(router.currentRoute.value.query).toEqual({ size: '100' })
        await result.setSize(50)
        expect(router.currentRoute.value.query).toEqual({})
    })
})
