import { Place } from './api'

export const clock = (minutes: number) => `${Math.floor(minutes / 60) % 24}:${String(minutes % 60).padStart(2, '0')}`
export const duration = (minutes: number) => (minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`)

export function parseClock(text: string): number | null {
  const m = text.match(/^(\d{1,2}):(\d{2})$/)
  return m && +m[1] < 24 && +m[2] < 60 ? +m[1] * 60 + +m[2] : null
}

// Game day 0 is a Monday: the save at day 1809, 11:17 was a Thursday in the game.
const DAYS = ['po', 'út', 'st', 'čt', 'pá', 'so', 'ne']
export const weekday = (gameTime: number) => DAYS[Math.floor(gameTime / 1440) % 7]

// The planner writes an offer valid for 3 game days from the time of the save (HOLD_MINUTES in core/src/save.rs).
export const OFFER_DAYS = 3

// Each freight job waits longer for the jobs before it, a day for 800 km and the time on ferries (`days` in core/src/freight.rs).
export const jobDays = (before: { shownKm: number; ferryTime: number }[]) =>
  before.reduce((days, job) => days + Math.ceil((job.shownKm * 1440 + job.ferryTime * 800) / (800 * 1440)), OFFER_DAYS)
export const dayCount = (n: number) => `${n} ${n === 1 ? 'den' : n < 5 ? 'dny' : 'dnů'}`

// An offer departs at its time of day, today if it is still ahead, otherwise tomorrow.
export function nextDeparture(gameTime: number, departure: number) {
  const now = gameTime % 1440
  return gameTime - now + departure + (departure < now ? 1440 : 0)
}

export const companyName = (p: Place) => (p.depot ? `${p.company} (${p.depot})` : p.company)

export const KM_PER_MILE = 1.609344

export const URGENCY = ['Běžná', 'Důležitá', 'Spěšná']
