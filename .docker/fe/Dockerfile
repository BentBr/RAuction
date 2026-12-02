# syntax=docker/dockerfile:1.7
# The frontend: the built single-page app served by nginx, which proxies /api/ to the api
# service. Build context is the repository root (fe/openapi.json is the API contract the
# types are generated from).

# The build output does not depend on the CPU architecture, so Node runs on the build
# platform and only nginx ships per architecture.
FROM --platform=$BUILDPLATFORM node:24.22.3-alpine AS build
WORKDIR /app
# corepack provides the pnpm version pinned in fe/package.json ("packageManager").
RUN corepack enable
COPY fe/package.json fe/pnpm-lock.yaml fe/.npmrc ./
RUN pnpm install --frozen-lockfile
COPY fe/ ./
RUN pnpm openapi-codegen && pnpm exec vite build
# A .gz copy next to every text file of the build, for nginx's gzip_static.
RUN find dist -type f \( -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.json' -o -name '*.txt' -o -name '*.xml' \) -size +255c -exec gzip -9 -k {} +

FROM nginx:1.31.10-alpine
COPY .docker/fe/security-headers.conf /etc/nginx/security-headers.conf
COPY .docker/fe/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/dist /usr/share/nginx/html
EXPOSE 80
# The nginx worker processes run as the unprivileged `nginx` user; only the master process
# is root, which is what lets it listen on port 80.
HEALTHCHECK --interval=15s --timeout=5s --start-period=5s --retries=3 \
    CMD ["wget", "-q", "-O", "/dev/null", "http://127.0.0.1/"]
