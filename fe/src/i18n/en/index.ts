import app from './app'
import errors from './errors'
import market from './market'
import money from './money'
import scans from './scans'

export default { ...app, ...errors, ...market, ...money, ...scans }
