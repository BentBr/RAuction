import { defineStore } from 'pinia'
import { ref } from 'vue'

/** A title a page sets for itself (an item's name) instead of its route's name; `null` falls back to the route. */
export const usePageTitleStore = defineStore('pageTitle', () => {
    const title = ref<string | null>(null)
    return { title }
})
