<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'

import { useApplyTheme } from '@/composables/useApplyTheme'
import { useDocumentTitle } from '@/composables/useDocumentTitle'
import { useRulesetQueryReset } from '@/composables/useRulesetQueryReset'
import { useRulesetUrl } from '@/composables/useRulesetUrl'

import AppFooter from './AppFooter.vue'
import AppHeader from './AppHeader.vue'
import RulesetStatus from './RulesetStatus.vue'

const { t } = useI18n()
useDocumentTitle()
useApplyTheme()
useRulesetQueryReset()
useRulesetUrl()
const route = useRoute()

/** Move focus to the main content without putting `#main` in the address. */
function skipToMain(): void {
    document.getElementById('main')?.focus()
}
</script>

<template>
    <v-app>
        <a class="skip-link" href="#main" @click.prevent="skipToMain">{{ t('nav.skip') }}</a>
        <AppHeader />
        <v-main id="main" tabindex="-1">
            <v-container fluid class="shell-content">
                <RulesetStatus v-if="route.name !== 'health'" class="shell-status" />
                <router-view />
            </v-container>
        </v-main>
        <AppFooter />
    </v-app>
</template>

<style scoped>
.shell-status {
    text-align: right;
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
