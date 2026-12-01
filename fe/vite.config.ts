import { fileURLToPath, URL } from 'node:url'

import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'
import vuetify from 'vite-plugin-vuetify'

export default defineConfig({
    plugins: [vue(), vuetify({ autoImport: true })],
    resolve: {
        alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
    },
    server: {
        port: 5173,
        host: '0.0.0.0',
        strictPort: true,
        allowedHosts: ['rauction.docker', 'localhost'],
        proxy: {
            // Inside the compose network the API is `api:8080`; override for a host-side run.
            '/api': {
                target: process.env['VITE_API_PROXY_TARGET'] ?? 'http://api:8080',
                changeOrigin: true,
            },
        },
    },
})
