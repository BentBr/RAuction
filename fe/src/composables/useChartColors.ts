import { computed } from 'vue'
import { useTheme } from 'vuetify'

/** A hex colour (`#rgb` or `#rrggbb`) with some transparency; anything else is returned as it is. */
function withAlpha(color: string, alpha: string): string {
    const short = /^#([0-9a-f])([0-9a-f])([0-9a-f])$/i.exec(color)
    if (short)
        return `#${short[1] ?? ''}${short[1] ?? ''}${short[2] ?? ''}${short[2] ?? ''}${short[3] ?? ''}${short[3] ?? ''}${alpha}`
    return /^#[0-9a-f]{6}$/i.test(color) ? `${color}${alpha}` : color
}

/**
 * The colours a chart draws with, read from the active theme so that a theme change redraws it:
 * the faction colours, the text and the grid lines.
 */
export function useChartColors() {
    const theme = useTheme()
    return computed(() => {
        const colors = theme.current.value.colors
        const color = (name: string): string => {
            const value = colors[name]
            return typeof value === 'string' ? value : ''
        }
        return {
            factions: {
                alliance: color('faction-alliance'),
                horde: color('faction-horde'),
                neutral: color('faction-neutral'),
            },
            /** The faction colours made translucent, for a bar whose figure is still incomplete. */
            partial: {
                alliance: withAlpha(color('faction-alliance'), '80'),
                horde: withAlpha(color('faction-horde'), '80'),
                neutral: withAlpha(color('faction-neutral'), '80'),
            },
            text: color('on-surface'),
            grid: withAlpha(color('on-surface'), '26'),
        }
    })
}
