import type { components } from './schema'

type Schemas = components['schemas']

export type Market = Schemas['MarketDto']
export type Scan = Schemas['ScanDto']
export type PageMeta = Schemas['PageMeta']
export type ErrorBody = Schemas['ErrorBody']
export type ErrorCode = Schemas['ErrorCode']

/** A page of rows with the paging block of the list envelope. */
export interface Page<T> {
    items: T[]
    meta: PageMeta
}
