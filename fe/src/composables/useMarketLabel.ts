import { useI18n } from 'vue-i18n'

import type { Market } from '@/api/types'
import { formatCount } from '@/utils/number'

/** How a market reads in pickers: a title and a line with its listing counts. */
export function useMarketLabel() {
    const { t } = useI18n()
    return {
        title: (market: Market): string => t('market.option', { name: market.name, id: market.house_id }),
        subtitle: (market: Market): string =>
            t('market.counts', {
                items: formatCount(market.items.listing_count),
                commodities: formatCount(market.commodities.listing_count),
            }),
    }
}
