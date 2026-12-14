FROM docker.io/library/node:24-slim AS build
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates && rm -rf /var/lib/apt/lists/* && npm i -g pnpm@11.21.0
COPY . .
RUN pnpm install --frozen-lockfile && scripts/fetch-zk-artifacts.sh && scripts/build-site.sh

FROM docker.io/library/caddy:2-alpine
COPY infra/Caddyfile /etc/caddy/Caddyfile
COPY --from=build /src/apps/web/dist /srv/app
COPY --from=build /src/apps/site/dist /srv/site
