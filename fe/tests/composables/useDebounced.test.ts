import { effectScope, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { useDebouncedCall } from '@/composables/useDebouncedCall'
import { useDebouncedText } from '@/composables/useDebouncedText'

beforeEach(() => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
})
afterEach(() => {
    vi.useRealTimers()
})

describe('useDebouncedCall', () => {
    it('runs the last call once the calls stopped', () => {
        const action = vi.fn()
        const scope = effectScope()
        const { schedule } = scope.run(() => useDebouncedCall(action)) ?? { schedule: vi.fn() }
        schedule('a')
        schedule('b')
        vi.advanceTimersByTime(299)
        expect(action).not.toHaveBeenCalled()
        vi.advanceTimersByTime(1)
        expect(action).toHaveBeenCalledOnce()
        expect(action).toHaveBeenCalledWith('b')
    })

    it('flush runs the pending call at once, and only once', () => {
        const action = vi.fn()
        const scope = effectScope()
        const { schedule, flush } = scope.run(() => useDebouncedCall(action)) ?? { schedule: vi.fn(), flush: vi.fn() }
        flush()
        expect(action).not.toHaveBeenCalled()
        schedule('a')
        flush()
        vi.advanceTimersByTime(1000)
        expect(action).toHaveBeenCalledOnce()
        expect(action).toHaveBeenCalledWith('a')
    })

    it('runs a pending call when its scope ends instead of dropping it', () => {
        const action = vi.fn()
        const scope = effectScope()
        const { schedule } = scope.run(() => useDebouncedCall(action)) ?? { schedule: vi.fn() }
        schedule('typed')
        scope.stop()
        expect(action).toHaveBeenCalledWith('typed')
        vi.advanceTimersByTime(1000)
        expect(action).toHaveBeenCalledOnce()
    })

    it('cancel drops the pending call', () => {
        const action = vi.fn()
        const scope = effectScope()
        const { schedule, cancel } = scope.run(() => useDebouncedCall(action)) ?? {
            schedule: vi.fn(),
            cancel: vi.fn(),
        }
        schedule('a')
        cancel()
        scope.stop()
        vi.advanceTimersByTime(1000)
        expect(action).not.toHaveBeenCalled()
    })
})

describe('useDebouncedText', () => {
    function setup(initial = '') {
        const source = ref(initial)
        const commit = vi.fn()
        const scope = effectScope()
        const field = scope.run(() =>
            useDebouncedText(
                () => source.value,
                commit,
                (value) => value.trim(),
            ),
        )
        if (field === undefined) throw new Error('no field')
        return { source, commit, scope, ...field }
    }

    it('commits the typed value after the delay', async () => {
        const { text, commit } = setup()
        text.value = 'sword'
        await nextTick()
        vi.advanceTimersByTime(300)
        expect(commit).toHaveBeenCalledWith('sword')
    })

    it('commits a pending value on flush, on blur or Enter', async () => {
        const { text, commit, flush } = setup()
        text.value = 'sword'
        await nextTick()
        flush()
        expect(commit).toHaveBeenCalledWith('sword')
        vi.advanceTimersByTime(1000)
        expect(commit).toHaveBeenCalledOnce()
    })

    it('commits a pending value when its scope ends', async () => {
        const { text, commit, scope } = setup()
        text.value = 'axe'
        await nextTick()
        scope.stop()
        expect(commit).toHaveBeenCalledWith('axe')
    })

    it('does not commit a value equal to the current one', async () => {
        const { text, commit, flush } = setup('sword')
        text.value = '  sword '
        await nextTick()
        flush()
        vi.advanceTimersByTime(1000)
        expect(commit).not.toHaveBeenCalled()
    })

    it('drops a pending commit when the outside value changes, and shows the new value', async () => {
        const { text, source, commit } = setup()
        text.value = 'typed'
        await nextTick()
        source.value = 'from the URL'
        await nextTick()
        vi.advanceTimersByTime(1000)
        expect(commit).not.toHaveBeenCalled()
        expect(text.value).toBe('from the URL')
    })

    it('keeps text typed after a commit when the echo of that commit arrives', async () => {
        const { text, source, commit } = setup()
        text.value = 'sw'
        await nextTick()
        vi.advanceTimersByTime(300)
        expect(commit).toHaveBeenCalledWith('sw')
        text.value = 'swo'
        await nextTick()
        source.value = 'sw'
        await nextTick()
        expect(text.value).toBe('swo')
        vi.advanceTimersByTime(300)
        expect(commit).toHaveBeenLastCalledWith('swo')
    })

    it('resyncs on an outside change to a value it committed that was never echoed', async () => {
        const { text, source, commit } = setup()
        text.value = 'sw'
        await nextTick()
        vi.advanceTimersByTime(300)
        expect(commit).toHaveBeenCalledWith('sw')
        vi.advanceTimersByTime(5000)
        text.value = 'swo'
        await nextTick()
        source.value = 'sw'
        await nextTick()
        expect(text.value).toBe('sw')
    })

    it('reads a cleared field as empty', async () => {
        const { text, commit } = setup('x')
        text.value = null
        await nextTick()
        vi.advanceTimersByTime(300)
        expect(commit).toHaveBeenCalledWith('')
    })
})

describe('useDebouncedCall on another page', () => {
    it('drops a call whose page changed while it was pending, on its timer and on flush', () => {
        let page = '/items/1'
        const action = vi.fn()
        const scope = effectScope()
        const { schedule, flush } = scope.run(() => useDebouncedCall(action, 300, () => page)) ?? {
            schedule: vi.fn(),
            flush: vi.fn(),
        }
        schedule('a')
        page = '/items/2'
        vi.advanceTimersByTime(1000)
        schedule('b')
        page = '/items/3'
        flush()
        scope.stop()
        expect(action).not.toHaveBeenCalled()
    })

    it('runs a call on the page it was scheduled on', () => {
        const action = vi.fn()
        const scope = effectScope()
        const { schedule } = scope.run(() => useDebouncedCall(action, 300, () => '/items/1')) ?? { schedule: vi.fn() }
        schedule('a')
        vi.advanceTimersByTime(300)
        expect(action).toHaveBeenCalledWith('a')
    })
})
