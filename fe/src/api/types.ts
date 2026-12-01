import type { components } from './schema'

type Schemas = components['schemas']

export type Ruleset = Schemas['RulesetDto']
export type RulesetMarket = Schemas['RulesetMarketDto']
export type Faction = Schemas['FactionDto']
export type HealthBody = Schemas['HealthBody']
export type Health = Schemas['HealthDto']
export type Scan = Schemas['ScanDto']
export type PageMeta = Schemas['PageMeta']
export type ErrorBody = Schemas['ErrorBody']
export type ErrorCode = Schemas['ErrorCode']

/** A page of rows with the paging block of the list envelope. */
export interface Page<T> {
    items: T[]
    meta: PageMeta
}
