<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useNow } from '@/composables/useNow'

// Small brand icons next to the names of the stack. The assets are imported so the build hashes their URLs.
//   Ferris: CC0, from rustacean.net (the unofficial Rust mascot).
//   Vue.js: the two-triangle logo, redrawn from the brand guide.
import ferrisIcon from '@/assets/brand/ferris.svg'
import vueIcon from '@/assets/brand/vue.svg'

/**
 * The footer of every page: copyright with the company link, what the app is built with, and a
 * link to the source code. `now`
 * is the current time in ms; the app clock when not given.
 */
const props = defineProps<{ now?: number }>()
const { t } = useI18n()
const now = useNow(() => props.now)
const year = computed(() => new Date(now.value).getFullYear())
// Names, the same in every language.
const COMPANY = 'Slothlike'
const RUST = 'Rust'
const VUE = 'Vue.js'
const SOURCE_URL = 'https://github.com/BentBr/RAuction'
// A symbol, the same in every language.
const HEART = '❤'
</script>

<template>
    <footer class="app-footer text-medium-emphasis">
        <div class="app-footer__inner">
            <span class="app-footer__copyright"
                >{{ t('footer.copyright', { year }) }}
                <a class="app-footer__company" href="https://slothlike.eu" target="_blank" rel="noopener">{{
                    COMPANY
                }}</a>. {{ t('footer.rights') }}</span
            >
            <span class="app-footer__stack">
                {{ t('footer.builtWith') }}
                <img :src="ferrisIcon" class="app-footer__icon" alt="" />
                {{ RUST }} {{ t('footer.and') }}
                <img :src="vueIcon" class="app-footer__icon" alt="" />
                {{ VUE }}
            </span>
            <!-- The heart is decoration; the link's name for assistive tech says where it leads. -->
            <a
                class="app-footer__source"
                :href="SOURCE_URL"
                target="_blank"
                rel="noopener"
                :aria-label="t('footer.sourceAria')"
                >{{ t('footer.source') }} <span aria-hidden="true">{{ HEART }}</span></a
            >
        </div>
    </footer>
</template>

<style scoped>
.app-footer {
    border-top: 1px solid rgba(var(--v-border-color), var(--v-border-opacity));
    padding: 20px 16px;
    font-size: 13px;
    line-height: 1.6;
}
.app-footer__inner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    max-width: 1600px;
    margin-inline: auto;
}
.app-footer__company {
    color: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
}
.app-footer__source {
    color: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
    white-space: nowrap;
}
.app-footer__source:hover,
.app-footer__source:focus-visible,
.app-footer__company:hover,
.app-footer__company:focus-visible {
    color: rgb(var(--v-theme-primary));
}
.app-footer__stack {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
}
.app-footer__icon {
    height: 1.2em;
    width: auto;
    flex: none;
}
</style>
