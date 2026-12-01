import app from './app'
import copperInput from './copperInput'
import errors from './errors'
import faction from './faction'
import health from './health'
import items from './items'
import money from './money'
import ruleset from './ruleset'
import scans from './scans'
import theme from './theme'

export default {
    ...app,
    ...copperInput,
    ...errors,
    ...faction,
    ...health,
    ...items,
    ...money,
    ...ruleset,
    ...scans,
    ...theme,
}
