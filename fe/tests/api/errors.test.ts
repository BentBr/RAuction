import { describe, expect, it } from 'vitest'

import { ApiError, errorMessageKey, isRetryable } from '@/api/errors'
import { createQueryClient } from '@/api/queryClient'
import type { ErrorCode } from '@/api/types'
import { unwrap } from '@/api/unwrap'
import { createAppI18n } from '@/i18n'
import { ERROR_CODE_TEXTS } from '@/i18n/en/errors'

describe('ApiError', () => {
    it('carries the status, code and parameter of the envelope', () => {
        const error = new ApiError(400, { code: 'invalid_parameter', message: 'bad size', param: 'size' })
        expect(error).toMatchObject({ status: 400, code: 'invalid_parameter', message: 'bad size', param: 'size' })
    })

    it('has no parameter when the envelope has none', () => {
        expect(new ApiError(404, { code: 'not_found', message: 'x' }).param).toBeNull()
    })
})

describe('errorMessageKey', () => {
    it('maps every API code to its text', () => {
        expect(errorMessageKey(new ApiError(404, { code: 'not_found', message: 'x' }))).toBe('errors.not_found')
        expect(errorMessageKey(new ApiError(503, { code: 'unavailable', message: 'x' }))).toBe('errors.unavailable')
    })

    it('has a text for every code and no other text among them', () => {
        const i18n = createAppI18n().global
        for (const code of Object.keys(ERROR_CODE_TEXTS)) expect(i18n.te(`errors.${code}`)).toBe(true)
        expect(Object.keys(ERROR_CODE_TEXTS)).toEqual(['invalid_parameter', 'not_found', 'unavailable', 'internal'])
    })

    it('reads a code it has no text for as the generic text', () => {
        // A newer server may send a code the generated type does not list.
        const code = 'teapot' as ErrorCode
        expect(errorMessageKey(new ApiError(418, { code, message: 'x' }))).toBe('errors.unknown')
        // Nor does a name every object inherits count as a code.
        expect(errorMessageKey(new ApiError(500, { code: 'toString' as ErrorCode, message: 'x' }))).toBe(
            'errors.unknown',
        )
    })

    it('has a generic text for anything else', () => {
        expect(errorMessageKey(new TypeError('Failed to fetch'))).toBe('errors.unknown')
        expect(errorMessageKey('boom')).toBe('errors.unknown')
    })
})

describe('isRetryable', () => {
    it('retries network failures and server errors only', () => {
        expect(isRetryable(new TypeError('Failed to fetch'))).toBe(true)
        expect(isRetryable(new ApiError(503, { code: 'unavailable', message: 'x' }))).toBe(true)
        expect(isRetryable(new ApiError(400, { code: 'invalid_parameter', message: 'x' }))).toBe(false)
        expect(isRetryable(new ApiError(404, { code: 'not_found', message: 'x' }))).toBe(false)
    })
})

describe('query client retry policy', () => {
    it('stops after two retries and never retries a rejected request', () => {
        const retry = createQueryClient().getDefaultOptions().queries?.retry
        if (typeof retry !== 'function') throw new Error('expected a retry function')
        const unavailable = new ApiError(503, { code: 'unavailable', message: 'x' })
        expect(retry(0, unavailable)).toBe(true)
        expect(retry(1, unavailable)).toBe(true)
        expect(retry(2, unavailable)).toBe(false)
        expect(retry(0, new ApiError(400, { code: 'invalid_parameter', message: 'x' }))).toBe(false)
    })

    it('can switch retrying off', () => {
        expect(createQueryClient({ retry: false }).getDefaultOptions().queries?.retry).toBe(false)
    })
})

describe('unwrap', () => {
    it('returns the body', async () => {
        await expect(unwrap(Promise.resolve({ data: { a: 1 } }))).resolves.toEqual({ a: 1 })
    })

    it('rejects an empty response', async () => {
        await expect(unwrap(Promise.resolve({}))).rejects.toThrow('empty response')
    })
})
