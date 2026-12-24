import * as all from 'lucide-react'

/** Models remember names of drawings that were renamed or never existed. One wrong name must not stop the page. */
const missing = (name) => (/^[A-Z]/.test(name) ? all.Circle : undefined)
window.LucideReact = all
__prometheus.libraries['lucide-react'] = { ...all, [Symbol.for('missing')]: missing }
