import { Option } from './Select'

export type Ranks = { tightSchedule: number; satisfactionDecrease: number; lowAcceleration: number }

// Which skill each rank stands for is inferred from the names in skills.data; only the time effect of tight_schedule_rank is verified.
export const SKILLS: { key: keyof Ranks; label: string }[] = [
  { key: 'tightSchedule', label: 'Náročné jízdní řády' },
  { key: 'satisfactionDecrease', label: 'Prémiové služby' },
  { key: 'lowAcceleration', label: 'Pohodlná jízda' },
]
// The game never gives a tour a tight schedule.
export const TOUR_SKILLS = SKILLS.filter((s): s is { key: Exclude<keyof Ranks, 'tightSchedule'>; label: string } => s.key !== 'tightSchedule')

const LEVELS = ['bez dovednosti', 'mírné', 'náročné', 'obtížné']
export const levelOptions: Option[] = LEVELS.map((level, i) => ({ value: String(i), label: `${i} – ${level}` }))
