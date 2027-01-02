import { invoke, isTauri } from '@tauri-apps/api/core'
import { Ranks } from './skills'

// In the app the commands go to Rust directly, in the browser to the dev server.
export async function call<T>(cmd: string, args: object = {}): Promise<T> {
  if (isTauri()) return invoke<T>('call', { cmd, args })
  const res = await fetch(`/api/${cmd}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(args),
  })
  const body = await res.json()
  if (!res.ok) throw body.error ?? res.statusText
  return body as T
}

export type SaveEntry = { path: string; profile: string; folder: string; name: string; game_time: number; modified: number }
export type OpenedSave = { gameTime: number; cities: string[]; tourCities: string[] }
export type Segment = { from: string; to: string; distance: number; time: number; base_time: number; ferry_time: number }
export type Tour = { viewpoint: string; segments: Segment[] }
export type OfferedTour = Tour & { slot: string; departure: number; satisfactionDecrease: number; lowAcceleration: number }
export type OfferedLine = { slot: string; segments: Segment[]; departure: number; ranks: Ranks }
export type WriteItem =
  | { kind: 'line'; cities: string[]; slot?: string; departure: number; ranks: Ranks }
  | { kind: 'tour'; city: string; viewpoint: string; slot?: string; departure: number; ranks: Ranks }
// `departureAt` and `arrivalAt` (game minutes) are what the player plans, the save only keeps the time of day of the departure.
export type QueuedItem = WriteItem & { label: string; departureAt: number; arrivalAt: number }

// Freight market. `id` of a company is `<company>.<city>`.
export type Place = { id: string; company: string; depot: string | null; city: string; state: string; discovered: boolean; slots: number; loaded: boolean; unloaded: boolean; hidden: boolean; deadEnd: boolean }
export type OpenedFreightSave = { gameTime: number; savedAt: number; distances: number }
export type Cargo = { id: string; name: string; bodies: string[]; carried: boolean; namesake: boolean; hidden: boolean }
export type Target = Place & { km: number | null; exact: boolean; ferryTime: number }
export type Load = { variant: string; definition: string; body: string; chain: string | null; axles: number; units: number; mass: number }
export type WrittenJobs = { folder: string; jobs: { km: number; expires: number }[] }
export type NewJob = { source: string; target: string; cargo: string; variant: string; definition: string; urgency: number; km: number | null }
// `km` of the job is only what the player typed, `shownKm` is what they saw when adding it.
export type QueuedJob = { job: NewJob; from: Place; to: Place; cargo: string; namesake: boolean; load: Load; trailer: string; shownKm: number; ferryTime: number; estimated: boolean }
