import type { components, paths } from './schema'

type Schemas = components['schemas']

export type Ruleset = Schemas['RulesetDto']
export type RulesetMarket = Schemas['RulesetMarketDto']
export type Faction = Schemas['FactionDto']
export type HealthBody = Schemas['HealthBody']
export type Health = Schemas['HealthDto']
export type Scan = Schemas['ScanDto']
export type ScanErrorKind = Schemas['ScanErrorKind']
export type RulesetItem = Schemas['RulesetItemDto']
export type FactionFigures = Schemas['FactionFiguresDto']
export type RulesetItemDetail = Schemas['RulesetItemDetailDto']
export type FactionDetail = Schemas['FactionDetailDto']
export type ItemVariant = Schemas['VariantDto']
export type VariantLabel = Schemas['VariantLabelDto']
export type StatDto = Schemas['StatDto']
export type ItemTooltip = Schemas['ItemTooltipDto']
export type Tooltip = Schemas['TooltipDto']
export type Category = Schemas['CategoryDto']
export type Listing = Schemas['ListingDto']
export type HistoryPoint = Schemas['HistoryPointDto']
export type HistoryRange = Schemas['RangeParam']
export type RulesetSortColumn = Schemas['RulesetSortColumn']
export type RulesetItemQuery = NonNullable<paths['/api/v1/rulesets/{key}/items']['get']['parameters']['query']>
export type RulesetDeal = Schemas['RulesetDealDto']
export type RulesetDealQuery = NonNullable<paths['/api/v1/rulesets/{key}/deals']['get']['parameters']['query']>
export type DealThresholds = Schemas['DealThresholdsDto']
export type DealSettingsInfo = Schemas['DealSettingsDto']
export type PageMeta = Schemas['PageMeta']
export type ErrorBody = Schemas['ErrorBody']
export type ErrorCode = Schemas['ErrorCode']

/** A page of rows with the paging block of the list envelope. */
/** The points of a price history with the range they were fetched for. */
export interface History {
    range: HistoryRange
    points: HistoryPoint[]
}

export interface Page<T> {
    items: T[]
    meta: PageMeta
}

/** A page of suggested buys with the thresholds they were scored with next to the server defaults. */
export interface DealPage extends Page<RulesetDeal> {
    settings: DealSettingsInfo
}
