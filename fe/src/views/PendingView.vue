<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
    <v-alert type="info" :text="t('app.pending')" />
</template>
