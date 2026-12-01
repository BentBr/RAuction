import type { Faction } from '@/api/types'

export default {
    faction: {
        noHouse: 'No auction house data for this faction yet.',
        noHouseFor: 'No auction house data yet for: {names}.',
        ...({
            alliance: { name: 'Alliance', cities: 'Stormwind, Ironforge, Darnassus' },
            horde: { name: 'Horde', cities: 'Orgrimmar, Undercity, Thunder Bluff' },
            neutral: { name: 'Blackwater', cities: 'Booty Bay, Gadgetzan, Everlook' },
        } satisfies Record<Faction, { name: string; cities: string }>),
    },
}
