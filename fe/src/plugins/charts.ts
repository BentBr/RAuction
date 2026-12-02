import { CategoryScale, Chart, Legend, LinearScale, LineElement, PointElement, Tooltip } from 'chart.js'

// Register only the parts the price charts use, so the rest of Chart.js stays out of the bundle.
Chart.register(CategoryScale, LinearScale, LineElement, PointElement, Tooltip, Legend)
