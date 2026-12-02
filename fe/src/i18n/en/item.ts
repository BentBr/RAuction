import type { HistoryRange, TimeLeft } from '@/api/types'
import type { PriceMetric } from '@/utils/history'

export default {
    item: {
        notKnown: 'This item is not known in this ruleset.',
        backToList: 'Back to the item list',
        cheapest: 'Cheapest',
        noHouse: 'No data for this auction house yet.',
        notListed: 'Not listed',
        unitsListed: '{count} unit listed | {count} units listed',
        soldPerDay: 'About {count} sold per day (estimated)',
        variant: 'Variant',
        documentTitle: '{name} {variant}',
        history: {
            title: 'Price history',
            range: 'Time range',
            metric: 'Price shown',
            ranges: { day: 'Day', week: 'Week', month: 'Month', quarter: 'Quarter', all: 'All' } satisfies Record<
                HistoryRange,
                string
            >,
            metrics: { min: 'Lowest price', median: 'Median price' } satisfies Record<PriceMetric, string>,
            todaySoFar: 'today so far',
            soldSummary: 'Estimated units sold per day, per faction',
            day: 'Day',
            soldTitle: 'Units sold per day (estimated)',
            noSold: 'No estimated sales in this period.',
            soldFailed: 'The estimated sales could not be loaded.',
            empty: 'No price history for this variant in the range yet.',
            summary: 'Lowest and latest value of the {metric} in the range, per faction',
            metricName: { min: 'lowest price', median: 'median price' } satisfies Record<PriceMetric, string>,
            faction: 'Faction',
            lowest: 'Lowest in range',
            latest: 'Latest',
            noPrices: 'No prices',
        },
        listings: {
            title: 'Current listings',
            faction: 'Auction house',
            empty: 'No active listings of this variant in this auction house.',
            unitPrice: 'Unit price',
            quantity: 'Quantity',
            bid: 'Bid',
            timeLeft: 'Time left',
            firstSeen: 'First seen',
            timeLefts: {
                SHORT: 'Under 30 min',
                MEDIUM: '30 min – 2 h',
                LONG: '2 – 12 h',
                VERY_LONG: 'Over 12 h',
            } satisfies Record<TimeLeft, string>,
        },
    },
}
