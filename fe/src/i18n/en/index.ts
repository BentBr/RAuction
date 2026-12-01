import app from './app'
import errors from './errors'
import faction from './faction'
import health from './health'
import money from './money'
import ruleset from './ruleset'
import scans from './scans'
import theme from './theme'

export default { ...app, ...errors, ...faction, ...health, ...money, ...ruleset, ...scans, ...theme }
