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
