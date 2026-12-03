import type { FACTIONS } from '@/utils/faction'
import type { HISTORY_RANGES } from '@/utils/history'
import type { SORT_COLUMNS } from '@/utils/itemFilters'

import type { components, paths } from './schema'

type Schemas = components['schemas']

/**
 * The tie between a contract enum and the hand-written list the app iterates in a fixed order.
 * The layers below `api/` cannot name a generated type, so those lists live in `utils/` and are
 * checked here: `typecheck` fails on the alias of the enum when its list names a value the contract
 * does not have (`Known`) or lacks one the contract has (`Complete`).
 */
type Known<Contract, Listed extends Contract> = Listed
type Complete<Listed, Contract extends Listed> = Contract
type Member<List extends readonly unknown[]> = List[number]

export type Ruleset = Schemas['RulesetDto']
export type RulesetMarket = Schemas['RulesetMarketDto']
export type Faction = Complete<Known<Schemas['Faction'], Member<typeof FACTIONS>>, Schemas['Faction']>
export type HealthBody = Schemas['HealthBody']
export type Health = Schemas['HealthDto']
export type Scan = Schemas['ScanDto']
export type ScanFailure = Schemas['ScanFailure']
export type ScanStatus = Schemas['ScanStatus']
export type SnapshotKind = Schemas['SnapshotKind']
export type RulesetItem = Schemas['RulesetItemDto']
export type FactionFigures = Schemas['FactionFiguresDto']
export type RulesetItemDetail = Schemas['RulesetItemDetailDto']
export type FactionDetail = Schemas['FactionDetailDto']
export type SaleFees = Schemas['SaleFeesDto']
export type ItemVariant = Schemas['VariantDto']
export type VariantLabel = Schemas['VariantLabelDto']
export type Stat = Schemas['Stat']
export type ItemTooltip = Schemas['ItemTooltipDto']
export type Tooltip = Schemas['TooltipDto']
export type Category = Schemas['CategoryDto']
export type Listing = Schemas['ListingDto']
export type TimeLeft = Schemas['TimeLeft']
export type HistoryPoint = Schemas['HistoryPointDto']
export type SalesPoint = Schemas['SalesPointDto']
export type HistoryRange = Complete<
    Known<Schemas['HistoryRange'], Member<typeof HISTORY_RANGES>>,
    Schemas['HistoryRange']
>
export type RulesetSortColumn = Complete<
    Known<Schemas['RulesetSortColumn'], Member<typeof SORT_COLUMNS>>,
    Schemas['RulesetSortColumn']
>
export type RulesetItemQuery = NonNullable<paths['/api/v1/rulesets/{key}/items']['get']['parameters']['query']>
export type RulesetDeal = Schemas['RulesetDealDto']
export type RulesetDealQuery = NonNullable<paths['/api/v1/rulesets/{key}/deals']['get']['parameters']['query']>
export type DealThresholds = Schemas['DealThresholdsDto']
export type DealSettingsInfo = Schemas['DealSettingsDto']
export type PageMeta = Schemas['PageMeta']
export type ErrorBody = Schemas['ErrorBody']
export type ErrorCode = Schemas['ErrorCode']

/** The points of a price history or a sales history with the range they were fetched for. */
export interface RangedPoints<Point> {
    range: HistoryRange
    points: Point[]
}

/** A page of rows with the paging block of the list envelope. */
export interface Page<T> {
    items: T[]
    meta: PageMeta
}

/** A page of suggested buys with the thresholds they were scored with next to the server defaults. */
export interface DealPage extends Page<RulesetDeal> {
    settings: DealSettingsInfo
}
