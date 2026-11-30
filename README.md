# rauction

Auction house scanner for WoW Forever: a Rust backend (scanner, API) with a Vue frontend.

## Configuration

Secrets live in a local, git-ignored `.env`, which compose hands to containers via
`env_file: .env`. Never commit it. Variables without a default are required.

| Variable | Default | Meaning |
| --- | --- | --- |
| `POSTGRES_USER` | `rauction` | Postgres user |
| `POSTGRES_PASSWORD` | none (required) | Postgres password (secret) |
| `POSTGRES_DB` | `rauction` | Postgres database name |
| `POSTGRES_HOST_PORT` | `5433` | Host loopback port for Postgres |
| `DATABASE_URL` | none (required) | Connection URL, `postgres://<user>:<password>@postgres:5432/<db>` (secret) |
| `BNET_CLIENT_ID` | none (required) | Battle.net API client id |
| `BNET_CLIENT_SECRET` | none (required) | Battle.net API client secret (secret) |
| `BNET_OAUTH_URL` | `https://oauth.battle.net/token` | OAuth token endpoint |
| `BNET_API_URL` | `https://eu.api.blizzard.com` | Game data API base URL |
| `BNET_REGION` | `eu` | Region |
| `BNET_NAMESPACE_DYNAMIC` | `dynamic-forever-eu` | Dynamic namespace (auctions) |
| `BNET_NAMESPACE_STATIC` | `static-forever-eu` | Static namespace (items) |
| `BNET_LOCALE` | `en_GB` | Locale for item names |
| `BNET_RULESET_ID` | `1` | Realm ruleset: 1 PvP, 2 Normal, 3 Roleplay, 15 Roleplay PvP |
| `SCAN_INTERVAL_SECONDS` | `600` | Seconds between scans (above 0) |
| `ITEM_LOOKUPS_PER_SECOND` | `10` | Item metadata lookups per second (above 0) |
| `RETENTION_ITEM_STATS_DAYS` | `30` | Days to keep per-item statistics |
| `RETENTION_ENDED_LISTINGS_DAYS` | `30` | Days to keep ended listings |
| `RETENTION_SCANS_DAYS` | `90` | Days to keep scan records |
| `DEALS_WINDOW_DAYS` | `14` | Days of history used to score deals (above 0) |
| `DEALS_MIN_DAYS` | `5` | Minimum days with data before an item is scored (above 0) |
| `DEALS_MIN_SOLD_PER_DAY` | `20` | Minimum estimated sales per day |
| `DEALS_MIN_DISCOUNT_BPS` | `2500` | Minimum discount in basis points (max 10000) |
| `DEALS_MAX_SHARE_BPS` | `2000` | Maximum share of daily volume a buy may take, basis points (max 10000) |
| `AH_CUT_BPS` | `500` | Auction house cut in basis points (max 10000) |
| `API_BIND` | `0.0.0.0:8080` | API listen address |
| `HTTP_PORT` | `8080` | Published HTTP port |

## Development

Everything runs in Docker. Start the database with `docker compose up -d postgres`.
