import { KM_PER_MILE } from './format'

export type Game = 'eut2' | 'ats'

const toMiles = (km: number) => Math.max(1, Math.round(km / KM_PER_MILE))

type Units = {
  /** Kilometres in the unit of the game, and the other way round. */
  distance: (km: number) => number
  km: (distance: number) => number
  unit: string
  unitName: string
  /** 10 000 km, the most the core writes (MAX_DISTANCE_KM in core/src/freight.rs). */
  maxDistance: number
  mass: (kg: number) => string
  /** Time zone of the save. */
  zone: string
}

export const UNITS: Record<Game, Units> = {
  eut2: {
    distance: (km) => km,
    km: (distance) => distance,
    unit: 'km',
    unitName: 'kilometrech',
    maxDistance: 10_000,
    mass: (kg) => `${(kg / 1000).toLocaleString('cs', { maximumFractionDigits: 1 })} t`,
    zone: 'CEST',
  },
  ats: {
    distance: toMiles,
    km: (miles) => Math.round(miles * KM_PER_MILE),
    unit: 'mil',
    unitName: 'mílích',
    maxDistance: 6213,
    mass: (kg) => `${Math.round(kg * 2.20462).toLocaleString('cs')} lb`,
    zone: 'MDT',
  },
}
