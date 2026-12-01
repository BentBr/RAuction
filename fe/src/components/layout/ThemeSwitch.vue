<script setup lang="ts">
import { mdiWeatherNight, mdiWhiteBalanceSunny } from '@mdi/js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useThemeStore } from '@/stores/theme'

const { t } = useI18n()
const store = useThemeStore()
const dark = computed(() => store.theme === 'dark')
</script>

<template>
    <v-btn
        icon
        class="theme-switch"
        :aria-label="t(dark ? 'theme.toLight' : 'theme.toDark')"
        :title="t(dark ? 'theme.toLight' : 'theme.toDark')"
        @click="store.toggle()"
    >
        <v-icon :icon="dark ? mdiWhiteBalanceSunny : mdiWeatherNight" />
    </v-btn>
</template>
