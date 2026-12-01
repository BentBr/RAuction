<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import MarketPicker from './MarketPicker.vue'

const { t } = useI18n()

const links = [
    { to: '/deals', label: 'nav.deals' },
    { to: '/items', label: 'nav.items' },
    { to: '/scans', label: 'nav.scans' },
] as const
</script>

<template>
    <v-app>
        <v-app-bar flat border="b" density="compact">
            <v-app-bar-title class="app-title">{{ t('app.name') }}</v-app-bar-title>
            <template #append>
                <MarketPicker />
            </template>
            <template #extension>
                <v-tabs :aria-label="t('nav.label')" density="compact" color="primary">
                    <v-tab v-for="link in links" :key="link.to" :to="link.to">{{ t(link.label) }}</v-tab>
                </v-tabs>
            </template>
        </v-app-bar>
        <v-main>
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
.shell-content {
    max-width: 1600px;
    min-width: 0;
}
</style>
