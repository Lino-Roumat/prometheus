import { createIcons, icons } from 'lucide'

const lucide = { icons, ...icons, createIcons: (how) => createIcons({ icons, ...how }) }
window.lucide = lucide
__prometheus.libraries.lucide = lucide
