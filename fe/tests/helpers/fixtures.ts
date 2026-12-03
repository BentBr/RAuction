import type {
    DealSettingsInfo,
    DealThresholds,
    Faction,
    FactionDetail,
    FactionFigures,
    HistoryPoint,
    Health,
    ItemTooltip,
    ItemVariant,
    Listing,
    Ruleset,
    RulesetDeal,
    RulesetItem,
    RulesetItemDetail,
    RulesetMarket,
    SaleFees,
    SalesPoint,
    Scan,
    Tooltip,
} from '@/api/types'

const HOUSE_IDS: Record<Faction, number> = { alliance: 110, horde: 113, neutral: 116 }

/** One house of a ruleset; `empty` zeroes the listing counts. */
export function rulesetMarket(
    faction: Faction,
    options: { houseId?: number; empty?: boolean; items?: number; commodities?: number } = {},
): RulesetMarket {
    const empty = options.empty ?? false
    const kind = (count: number) => ({
        listing_count: empty ? 0 : count,
        last_checked_at: null,
        last_modified_at: null,
        next_expected_at: null,
    })
    return {
        house_id: options.houseId ?? HOUSE_IDS[faction],
        faction,
        name: faction === 'neutral' ? 'Blackwater' : faction === 'horde' ? 'Horde' : 'Alliance',
        empty,
        items: kind(options.items ?? 1000),
        commodities: kind(options.commodities ?? 500),
    }
}

/** A ruleset with its three houses unless `markets` says otherwise. */
export function ruleset(
    key: string,
    options: {
        name?: string
        markets?: RulesetMarket[]
        lastScanAt?: string | null
        nextExpectedAt?: string | null
    } = {},
): Ruleset {
    return {
        key,
        last_scan_at: options.lastScanAt ?? null,
        next_expected_at: options.nextExpectedAt ?? null,
        name: options.name ?? key.toUpperCase(),
        markets: options.markets ?? [rulesetMarket('alliance'), rulesetMarket('horde'), rulesetMarket('neutral')],
    }
}

/** A stored scan that went fine; override fields per test. */
export function scan(id: number, overrides: Partial<Scan> = {}): Scan {
    return {
        id,
        kind: 'items',
        started_at: '2026-12-01T01:00:00Z',
        source_modified_at: '2026-12-01T00:55:00Z',
        listing_count: 1234,
        skipped_count: 2,
        status: 'ok',
        error: null,
        ...overrides,
    }
}

/** A healthy service; override fields per test. */
export function health(overrides: Partial<Health> = {}): Health {
    return {
        status: 'ok',
        version: '0.1.0',
        db_ok: true,
        db_latency_us: 1234,
        server_duration_us: 2500,
        scanner_ok: true,
        last_check_age_seconds: 42,
        last_scan_age_seconds: 300,
        request_id: '123e4567-e89b-12d3-a456-426614174000',
        ...overrides,
    }
}

/** The figures of one faction; listed at `price` copper, or not listed when it is `null`. */
export function figures(price: number | null, overrides: Partial<FactionFigures> = {}): FactionFigures {
    return {
        house_id: 110,
        min_price: price,
        quantity: price === null ? 0 : 12,
        estimated_sold_per_day: price === null ? 0 : 3,
        ...overrides,
    }
}

/** An item list row with the lowest price and spread derived from the three faction prices. */
export function rulesetItem(
    id: number,
    prices: { alliance?: number | null; horde?: number | null; neutral?: number | null } = {},
    overrides: Partial<RulesetItem> = {},
): RulesetItem {
    const { alliance = null, horde = null, neutral = null } = prices
    const listed = [alliance, horde, neutral].filter((price): price is number => price !== null)
    return {
        item_id: id,
        name: `Item ${String(id)}`,
        quality: 'EPIC',
        class_id: 2,
        subclass_id: 1,
        icon_url: null,
        lowest_price: listed.length === 0 ? null : Math.min(...listed),
        spread: listed.length < 2 ? null : Math.max(...listed) - Math.min(...listed),
        alliance: figures(alliance),
        horde: figures(horde, { house_id: 113 }),
        neutral: figures(neutral, { house_id: 116 }),
        ...overrides,
    }
}

/** A variant with its own figures; listed at `price` copper or not listed when `null`. */
export function variant(key: string, price: number | null, label: ItemVariant['variant_label'] = null): ItemVariant {
    return {
        variant: key,
        variant_label: label,
        min_price: price,
        quantity: price === null ? 0 : 5,
        estimated_sold_per_day: 1,
    }
}

/**
 * The fees of selling one unit at `price` copper: the house keeps `cutBps` of it, rounded down; nothing
 * to cut when the faction lists nothing (`null`). The deposit is 1s 20c at a rate of 20 %.
 */
export function saleFees(price: number | null, overrides: Partial<SaleFees> = {}): SaleFees {
    const cutBps = overrides.cut_bps ?? 500
    const cut = price === null ? null : Math.floor((price * cutBps) / 10000)
    return {
        cut_bps: cutBps,
        cut,
        net_price: price === null || cut === null ? null : price - cut,
        deposit_bps: 2000,
        deposit: 120,
        ...overrides,
    }
}

/** One faction of an item page: its house, the figures over its variants, the fees and the variants. */
export function factionDetail(
    price: number | null,
    variants: ItemVariant[] = [variant('', price)],
    overrides: Partial<FactionDetail> = {},
): FactionDetail {
    return {
        house_id: 110,
        min_price: price,
        quantity: price === null ? 0 : 12,
        estimated_sold_per_day: price === null ? 0 : 3,
        fees: saleFees(price),
        variants,
        ...overrides,
    }
}

/** An item page's data; the lowest price and the spread follow the faction prices. */
export function rulesetItemDetail(
    id: number,
    factions: { alliance?: FactionDetail; horde?: FactionDetail; neutral?: FactionDetail } = {},
    overrides: Partial<RulesetItemDetail> = {},
): RulesetItemDetail {
    const alliance = factions.alliance ?? factionDetail(null)
    const horde = factions.horde ?? factionDetail(null, undefined, { house_id: 113 })
    const neutral = factions.neutral ?? factionDetail(null, undefined, { house_id: 116 })
    const listed = [alliance, horde, neutral].flatMap((f) => (f.min_price === null ? [] : [f.min_price]))
    return {
        item_id: id,
        name: `Item ${String(id)}`,
        quality: 'EPIC',
        class_id: 2,
        subclass_id: 1,
        icon_url: null,
        lowest_price: listed.length === 0 ? null : Math.min(...listed),
        spread: listed.length < 2 ? null : Math.max(...listed) - Math.min(...listed),
        alliance,
        horde,
        neutral,
        ...overrides,
    }
}

/** A point of a price history at `at`. */
export function historyPoint(at: string, minPrice: number, overrides: Partial<HistoryPoint> = {}): HistoryPoint {
    return { at, min_price: minPrice, median_price: minPrice + 50, quantity: 10, ...overrides }
}

/** A point of a sales history at `at`: the estimated units sold in that scan or on that day. */
export function salesPoint(at: string, sold: number): SalesPoint {
    return { at, estimated_sold: sold }
}

/** An active listing. */
export function listing(price: number, overrides: Partial<Listing> = {}): Listing {
    return {
        unit_price: price,
        quantity: 5,
        bid: null,
        time_left: 'LONG',
        first_seen_at: '2026-12-01T01:00:00Z',
        ...overrides,
    }
}

/** A suggested buy of the item in the house of `faction`; override fields per test. */
export function rulesetDeal(id: number, overrides: Partial<RulesetDeal> = {}): RulesetDeal {
    return {
        item_id: id,
        name: `Item ${String(id)}`,
        quality: 'RARE',
        icon_url: null,
        variant: '',
        variant_label: null,
        buy_up_to: 7500,
        quantity: 4,
        cost: 28000,
        expected_profit: 9000,
        reference_price: 10000,
        suggested_price: 9500,
        net_price: 9025,
        cut: 1900,
        discount_bps: 2105,
        deposit: 240,
        estimated_sold_per_day: 40,
        days: 9,
        capped_by_cost: false,
        faction: 'alliance',
        house_id: 110,
        ...overrides,
    }
}

/** The server defaults the deals responses carry. */
export const DEAL_DEFAULTS: DealThresholds = {
    min_discount_bps: 2500,
    min_sold_per_day: 20,
    max_share_bps: 2000,
    window_days: 14,
    min_days: 5,
    class: null,
    subclass: null,
    max_sold_per_day: null,
    price_min: null,
    price_max: null,
    max_cost: null,
}

/** The `settings` block of a deals response: the defaults applied as they are. */
export const DEAL_SETTINGS: DealSettingsInfo = { applied: DEAL_DEFAULTS, defaults: DEAL_DEFAULTS }

/** The tooltip parts of an item with nothing to show; override what a test needs. */
export function tooltipParts(overrides: Partial<Tooltip> = {}): Tooltip {
    return {
        binding: null,
        unique: null,
        slot: null,
        item_type: null,
        armor: null,
        block: null,
        damage: null,
        speed: null,
        dps: null,
        stats: [],
        effects: [],
        durability: null,
        requirements: [],
        sell_price: null,
        description: null,
        set: null,
        container: null,
        crafting_reagent: null,
        starts_quest: null,
        name_note: null,
        reagents: [],
        source: 'forever',
        ...overrides,
    }
}

/** An item with its tooltip as the tooltip route answers; `tooltip: null` is an item without details. */
export function itemTooltip(id: number, overrides: Partial<ItemTooltip> = {}): ItemTooltip {
    const tooltip = overrides.tooltip === undefined ? tooltipParts() : overrides.tooltip
    return {
        item_id: id,
        name: `Item ${String(id)}`,
        quality: 'COMMON',
        level: 1,
        required_level: 0,
        icon_url: null,
        class_id: null,
        subclass_id: null,
        source: tooltip?.source ?? null,
        fetched_at: '2026-12-01T16:19:55Z',
        ...overrides,
        tooltip,
    }
}
