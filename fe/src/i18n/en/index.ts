import app from './app'
import errors from './errors'
import faction from './faction'
import money from './money'
import ruleset from './ruleset'
import scans from './scans'

export default { ...app, ...errors, ...faction, ...money, ...ruleset, ...scans }
