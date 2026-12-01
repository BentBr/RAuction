<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import { useRulesetTo } from '@/composables/useRulesetTo'

import RulesetPicker from './RulesetPicker.vue'
import ThemeSwitch from './ThemeSwitch.vue'

/**
 * The app bar in three parts: the navigation on the left, the title (a link to the start page) with
 * its tagline in the middle, the ruleset picker and theme switch on the right. On a narrow screen the
 * title stays centred on the first row and the navigation moves to a row of its own below.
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
                <RulesetPicker />
                <ThemeSwitch />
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
@media (max-width: 959px) {
    .app-header__grid {
        grid-template-areas:
            'brand tools'
            'nav nav';
        grid-template-columns: minmax(0, 1fr) auto;
        padding-inline: 8px;
    }
    .app-header__brand {
        /* Centred on the row, the picker sits to its right. */
        justify-self: center;
        padding-left: 56px;
    }
    .app-header__tagline {
        display: none;
    }
    .app-header__nav {
        justify-content: center;
        flex-wrap: wrap;
    }
}
</style>
