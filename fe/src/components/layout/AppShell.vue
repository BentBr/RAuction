<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import { useApplyTheme } from '@/composables/useApplyTheme'
import { useDocumentTitle } from '@/composables/useDocumentTitle'
import { useRulesetQueryReset } from '@/composables/useRulesetQueryReset'
import { useRulesetTo } from '@/composables/useRulesetTo'
import { useRulesetUrl } from '@/composables/useRulesetUrl'

import RulesetPicker from './RulesetPicker.vue'
import ThemeSwitch from './ThemeSwitch.vue'

const { t } = useI18n()
useDocumentTitle()
useApplyTheme()
useRulesetQueryReset()
useRulesetUrl()
const rulesetTo = useRulesetTo()

/** Move focus to the main content without putting `#main` in the address. */
function skipToMain(): void {
    document.getElementById('main')?.focus()
}

const links = [
    { to: '/deals', label: 'nav.deals' },
    { to: '/items', label: 'nav.items' },
    { to: '/scans', label: 'nav.scans' },
    { to: '/health', label: 'nav.health' },
] as const
</script>

<template>
    <v-app>
        <a class="skip-link" href="#main" @click.prevent="skipToMain">{{ t('nav.skip') }}</a>
        <v-app-bar flat border="b" density="compact">
            <v-app-bar-title class="app-title">{{ t('app.name') }}</v-app-bar-title>
            <template #append>
                <RulesetPicker />
                <ThemeSwitch />
            </template>
            <template #extension>
                <nav class="app-nav" :aria-label="t('nav.label')">
                    <v-btn v-for="link in links" :key="link.to" :to="rulesetTo(link.to)" class="app-nav__link">
                        {{ t(link.label) }}
                    </v-btn>
                </nav>
            </template>
        </v-app-bar>
        <v-main id="main" tabindex="-1">
            <v-container fluid class="shell-content">
                <router-view />
            </v-container>
        </v-main>
    </v-app>
</template>

<style scoped>
.app-title {
    flex: none;
    font-weight: 700;
    letter-spacing: 0.04em;
}
.app-nav {
    display: flex;
    gap: 4px;
    padding-inline: 8px;
    overflow-x: auto;
}
.app-nav__link.v-btn--active {
    color: rgb(var(--v-theme-primary));
}
.shell-content {
    max-width: 1600px;
    min-width: 0;
}
.skip-link {
    position: absolute;
    z-index: 2000;
    left: 8px;
    top: -48px;
    padding: 8px 12px;
    border-radius: 4px;
    background: rgb(var(--v-theme-surface-bright));
    color: rgb(var(--v-theme-on-surface));
}
.skip-link:focus {
    top: 8px;
}
</style>
