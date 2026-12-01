<script setup lang="ts">
import { mdiClose } from '@mdi/js'
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import { readStorage, writeStorage } from '@/utils/safeStorage'

const emit = defineEmits<{ dismissed: [] }>()

/** A short introduction above the suggested buys; closing it is remembered in this browser. */
const DISMISSED_KEY = 'rauction.dealsIntroDismissed'
const { t } = useI18n()
const headingId = useId()
const dismissed = ref(readStorage(DISMISSED_KEY) === 'true')

function dismiss(): void {
    dismissed.value = true
    writeStorage(DISMISSED_KEY, 'true')
    emit('dismissed')
}

const POINTS = ['scans', 'prices', 'history', 'buys'] as const
</script>

<template>
    <v-card
        v-if="!dismissed"
        class="deals-intro pa-4 mb-4"
        variant="outlined"
        tag="section"
        :aria-labelledby="headingId"
    >
        <div class="d-flex align-start justify-space-between ga-2">
            <h2 :id="headingId" class="text-subtitle-1 mb-2">{{ t('dealsIntro.title') }}</h2>
            <v-btn icon size="small" :aria-label="t('dealsIntro.dismiss')" @click="dismiss">
                <v-icon :icon="mdiClose" />
            </v-btn>
        </div>
        <ul class="text-body-2 pl-5">
            <li v-for="point in POINTS" :key="point">{{ t(`dealsIntro.points.${point}`) }}</li>
        </ul>
    </v-card>
</template>
