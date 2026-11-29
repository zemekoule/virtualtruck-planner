export const clock = (minutes: number) => `${Math.floor(minutes / 60) % 24}:${String(minutes % 60).padStart(2, '0')}`
export const duration = (minutes: number) => (minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`)

export function parseClock(text: string): number | null {
  const m = text.match(/^(\d{1,2}):(\d{2})$/)
  return m && +m[1] < 24 && +m[2] < 60 ? +m[1] * 60 + +m[2] : null
}
