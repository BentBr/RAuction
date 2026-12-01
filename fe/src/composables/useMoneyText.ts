import { useI18n } from 'vue-i18n'

import { moneyText } from '@/utils/money'

/** Format copper as text (`12g 34s 56c`) with the translated unit letters, for places a component cannot render. */
export function useMoneyText(): (copper: number) => string {
    const { t } = useI18n()
    return (copper) =>
        moneyText(copper, { gold: t('money.gold'), silver: t('money.silver'), copper: t('money.copper') })
}
