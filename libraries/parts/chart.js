import Chart from 'chart.js/auto'
import * as all from 'chart.js'

window.Chart = Chart
__prometheus.libraries.chart = { ...all, Chart, default: Chart }
