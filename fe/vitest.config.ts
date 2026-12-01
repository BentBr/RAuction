import { fileURLToPath, URL } from 'node:url'

import vue from '@vitejs/plugin-vue'
import vuetify from 'vite-plugin-vuetify'
import { defineConfig } from 'vitest/config'

export default defineConfig({
    plugins: [vue(), vuetify({ autoImport: true })],
    resolve: {
        alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
    },
    test: {
        environment: 'happy-dom',
        include: ['tests/**/*.test.ts'],
        setupFiles: ['tests/setup.ts'],
        server: { deps: { inline: ['vuetify'] } },
        coverage: {
            provider: 'v8',
            reporter: ['text', 'json-summary', 'lcov'],
            reportsDirectory: './coverage',
            include: ['src/**/*.{ts,vue}'],
            // Generated code, the bootstrap, the plugin wiring and pure type declarations only.
            exclude: [
                'src/api/schema.d.ts',
                'src/api/types.ts',
                'src/main.ts',
                'src/plugins/**',
                'src/vite-env.d.ts',
                'src/**/*.d.ts',
            ],
            thresholds: { lines: 90, statements: 90, functions: 90, branches: 90 },
        },
    },
})
