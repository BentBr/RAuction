/** `localStorage` access that never throws: storage can be blocked or full. */
export function readStorage(key: string): string | null {
    try {
        return localStorage.getItem(key)
    } catch {
        return null
    }
}

export function writeStorage(key: string, value: string): void {
    try {
        localStorage.setItem(key, value)
    } catch {
        // Persisting a preference is best effort.
    }
}
