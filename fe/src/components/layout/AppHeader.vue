<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import { useRulesetTo } from '@/composables/useRulesetTo'

import RulesetPicker from './RulesetPicker.vue'
import ThemeSwitch from './ThemeSwitch.vue'

/**
 * The app bar in three parts: the navigation on the left, the title (a link to the start page) with
 * its tagline in the middle, the ruleset picker and theme switch on the right. On a narrow screen the
 * title stays centred on the first row and the navigation moves to a row of its own below. On a phone
 * the picker gets a full-width row of its own too, so the whole ruleset name shows; the order in the
 * document (navigation, title, picker, theme switch) is the focus order at every width.
 */
const { t } = useI18n()
const rulesetTo = useRulesetTo()

const links = [
    { to: '/deals', label: 'nav.deals' },
    { to: '/items', label: 'nav.items' },
    { to: '/scans', label: 'nav.scans' },
    { to: '/health', label: 'nav.health' },
] as const
</script>

<template>
    <header class="app-header">
        <div class="app-header__grid">
            <nav class="app-header__nav" :aria-label="t('nav.label')">
                <v-btn v-for="link in links" :key="link.to" :to="rulesetTo(link.to)" class="app-header__link">
                    {{ t(link.label) }}
                </v-btn>
            </nav>
            <div class="app-header__brand">
                <router-link class="app-header__title" :to="rulesetTo('/deals')">{{ t('app.name') }}</router-link>
                <p class="app-header__tagline text-caption text-medium-emphasis">{{ t('app.tagline') }}</p>
            </div>
            <div class="app-header__tools">
                <RulesetPicker class="app-header__picker" />
                <ThemeSwitch class="app-header__theme" />
            </div>
        </div>
    </header>
</template>

<style scoped>
.app-header {
    background: rgb(var(--v-theme-surface));
    border-bottom: 1px solid rgba(var(--v-border-color), var(--v-border-opacity));
    color: rgb(var(--v-theme-on-surface));
}
.app-header__grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    grid-template-areas: 'nav brand tools';
    align-items: center;
    gap: 4px 12px;
    width: 100%;
    padding: 6px 16px;
}
.app-header__nav {
    grid-area: nav;
    display: flex;
    gap: 4px;
    min-width: 0;
}
.app-header__link.v-btn--active {
    color: rgb(var(--v-theme-primary));
}
.app-header__brand {
    grid-area: brand;
    text-align: center;
}
.app-header__title {
    color: inherit;
    font-size: 1.25rem;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-decoration: none;
}
.app-header__tagline {
    margin: 0;
}
.app-header__tools {
    grid-area: tools;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    min-width: 0;
}
@media (min-width: 600px) {
    /* Sharing a row with the title, the picker gives way and shortens a long name. */
    .app-header__picker {
        min-width: 0;
        max-width: 280px;
    }
    .app-header__picker :deep(.v-select__selection-text) {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
}
@media (max-width: 959px) {
    .app-header__grid {
        grid-template-areas:
            '. brand tools'
            'nav nav nav';
        padding-inline: 8px;
    }
    .app-header__tagline {
        display: none;
    }
    .app-header__nav {
        justify-content: center;
        flex-wrap: wrap;
    }
}
@media (max-width: 599px) {
    /* The picker and the theme switch become grid items of their own: the picker spans a row, the
       theme switch sits at the right edge of the title's row. */
    .app-header__grid {
        grid-template-areas:
            '. brand theme'
            'picker picker picker'
            'nav nav nav';
    }
    .app-header__tools {
        display: contents;
    }
    .app-header__picker {
        grid-area: picker;
    }
    .app-header__theme {
        grid-area: theme;
        justify-self: end;
    }
}
</style>
