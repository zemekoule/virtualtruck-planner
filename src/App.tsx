import { useEffect, useState } from 'react'
import { call, OpenedSave, SaveEntry, Segment } from './api'
import cityNames from './cities.json'

const names = cityNames as Record<string, string>
const cityName = (code: string) => names[code] ?? code
const byName = (a: string, b: string) => cityName(a).localeCompare(cityName(b), 'cs')

const clock = (minutes: number) => `${Math.floor(minutes / 60) % 24}:${String(minutes % 60).padStart(2, '0')}`
const duration = (minutes: number) => (minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`)
// The game adds a 15 min stop at every intermediate station (seen on the inserted Poznań line).
const STOP_MINUTES = 15

type Paths = { ets2Dir: string; db: string }
type Ranks = { tightSchedule: number; satisfactionDecrease: number; lowAcceleration: number }

// Which skill each rank stands for is inferred from the names in skills.data; only the time effect of tight_schedule_rank is verified.
const SKILLS: { key: keyof Ranks; label: string }[] = [
  { key: 'tightSchedule', label: 'Náročné jízdní řády (kratší časy)' },
  { key: 'satisfactionDecrease', label: 'Prémiové služby' },
  { key: 'lowAcceleration', label: 'Pohodlná jízda' },
]
const LEVELS = ['bez dovednosti', 'mírné', 'náročné', 'obtížné']

function loadPaths(): Paths | null {
  try {
    return JSON.parse(localStorage.getItem('paths') ?? 'null')
  } catch {
    return null
  }
}

function savePaths(paths: Paths) {
  try {
    localStorage.setItem('paths', JSON.stringify(paths))
  } catch {
    // Paths are a convenience only.
  }
}

export default function App() {
  const [paths, setPaths] = useState<Paths | null>(loadPaths)
  const [saves, setSaves] = useState<SaveEntry[]>([])
  const [savePath, setSavePath] = useState('')
  const [opened, setOpened] = useState<OpenedSave | null>(null)
  const [ranks, setRanks] = useState<Ranks>({ tightSchedule: 0, satisfactionDecrease: 0, lowAcceleration: 0 })
  const [route, setRoute] = useState<Segment[]>([])
  const [start, setStart] = useState('')
  const [next, setNext] = useState<Segment[]>([])
  const [departure, setDeparture] = useState('')
  const [name, setName] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [written, setWritten] = useState('')

  const fail = (e: unknown) => setError(String(e))

  useEffect(() => {
    if (paths) return
    call<{ ets2Dir: string | null; db: string | null }>('default_paths')
      .then((p) => setPaths({ ets2Dir: p.ets2Dir ?? '', db: p.db ?? '' }))
      .catch(fail)
  }, [paths])

  useEffect(() => {
    if (!paths?.ets2Dir) return
    savePaths(paths)
    call<SaveEntry[]>('list_saves', { ets2Dir: paths.ets2Dir })
      .then((list) => {
        setSaves(list)
        setSavePath((current) => (list.some((s) => s.path === current) ? current : (list[0]?.path ?? '')))
      })
      .catch(fail)
  }, [paths])

  useEffect(() => {
    setOpened(null)
    setStart('')
    setRoute([])
    setWritten('')
    if (!savePath) return
    setError('')
    setBusy(true)
    call<OpenedSave>('open_save', { save: savePath })
      .then((s) => {
        setOpened(s)
        setDeparture(clock((Math.floor((s.gameTime % 1440) / 60) + 1) * 60))
      })
      .catch(fail)
      .finally(() => setBusy(false))
  }, [savePath])

  const last = route.length ? route[route.length - 1].to : start
  useEffect(() => {
    setNext([])
    if (!last || !paths?.db) return
    call<Segment[]>('segments_from', { db: paths.db, city: last, tightSchedule: ranks.tightSchedule })
      .then((list) => setNext(list.sort((a, b) => byName(a.to, b.to))))
      .catch(fail)
  }, [last, paths?.db, ranks.tightSchedule])

  useEffect(() => {
    setName(start && route.length ? `${cityName(start)} → ${cityName(route[route.length - 1].to)}` : '')
  }, [start, route])

  const visited = new Set([start, ...route.map((s) => s.to)])
  const distance = route.reduce((sum, s) => sum + s.distance, 0)
  const driving = route.reduce((sum, s) => sum + s.time, 0) + Math.max(route.length - 1, 0) * STOP_MINUTES
  const departureMinutes = (() => {
    const m = departure.match(/^(\d{1,2}):(\d{2})$/)
    return m && +m[1] < 24 && +m[2] < 60 ? +m[1] * 60 + +m[2] : null
  })()

  async function write() {
    if (!paths || departureMinutes === null) return
    setError('')
    setBusy(true)
    try {
      const res = await call<{ folder: string }>('write_line', {
        save: savePath,
        db: paths.db,
        cities: [start, ...route.map((s) => s.to)],
        departure: departureMinutes,
        ranks,
        name,
      })
      setWritten(res.folder)
      setSaves(await call<SaveEntry[]>('list_saves', { ets2Dir: paths.ets2Dir }))
    } catch (e) {
      fail(e)
    } finally {
      setBusy(false)
    }
  }

  return (
    <main>
      <h1>Plánovač autobusových linek</h1>

      <section>
        <h2>Soubory</h2>
        <label>
          Složka ETS2
          <input value={paths?.ets2Dir ?? ''} onChange={(e) => setPaths({ db: paths?.db ?? '', ets2Dir: e.target.value })} />
        </label>
        <label>
          Databáze linek
          <input value={paths?.db ?? ''} onChange={(e) => setPaths({ ets2Dir: paths?.ets2Dir ?? '', db: e.target.value })} />
        </label>
        <label>
          Save
          <select value={savePath} onChange={(e) => setSavePath(e.target.value)}>
            {saves.map((s) => (
              <option key={s.path} value={s.path}>
                {s.profile} / {s.folder}
                {s.name ? ` – ${s.name}` : ''} ({new Date(s.modified * 1000).toLocaleString('cs')})
              </option>
            ))}
          </select>
        </label>
        {opened && (
          <p className="muted">
            Herní čas savu: den {Math.floor(opened.gameTime / 1440) + 1}, {clock(opened.gameTime % 1440)}
          </p>
        )}
      </section>

      {opened && (
        <section>
          <h2>Trasa</h2>
          <div className="skills">
            {SKILLS.map(({ key, label }) => (
              <label key={key}>
                {label}
                <select
                  value={ranks[key]}
                  onChange={(e) => {
                    setRanks({ ...ranks, [key]: +e.target.value })
                    // Segment times differ per tight schedule level, the route has to be built again.
                    if (key === 'tightSchedule') setRoute([])
                    setWritten('')
                  }}
                >
                  {LEVELS.map((level, i) => (
                    <option key={i} value={i}>
                      {i} – {level}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          </div>
          <label>
            Odkud
            <select
              value={start}
              onChange={(e) => {
                setStart(e.target.value)
                setRoute([])
                setWritten('')
              }}
            >
              <option value="">Vyber město</option>
              {[...opened.cities].sort(byName).map((c) => (
                <option key={c} value={c}>
                  {cityName(c)}
                </option>
              ))}
            </select>
          </label>

          {start && (
            <ol className="route">
              <li>{cityName(start)}</li>
              {route.map((s) => (
                <li key={s.to}>
                  {cityName(s.to)} <span className="muted">{s.distance} km, {duration(s.time)}{s.ferry_time ? `, trajekt ${duration(s.ferry_time)}` : ''}</span>
                </li>
              ))}
            </ol>
          )}
          {route.length > 0 && (
            <button className="secondary" onClick={() => setRoute(route.slice(0, -1))}>
              Odebrat poslední zastávku
            </button>
          )}

          {start && (
            <>
              <h3>Další zastávka z {cityName(last)}</h3>
              {next.length === 0 && <p className="muted">Z tohoto města nevede v databázi žádný úsek.</p>}
              <div className="options">
                {next.map((s) => (
                  <button key={s.to} disabled={visited.has(s.to)} onClick={() => setRoute([...route, s])}>
                    {cityName(s.to)}
                    <span>{s.distance} km · {duration(s.time)}</span>
                  </button>
                ))}
              </div>
            </>
          )}
        </section>
      )}

      {route.length > 0 && (
        <section>
          <h2>Zápis do savu</h2>
          <p>
            {route.length + 1} zastávek, {distance} km, jízdní řád {duration(driving)}
          </p>
          <label>
            Odjezd
            <input value={departure} onChange={(e) => setDeparture(e.target.value)} placeholder="11:00" />
          </label>
          <label>
            Název savu
            <input value={name} onChange={(e) => setName(e.target.value)} />
          </label>
          <p className="muted">Hra musí být zavřená. Původní save zůstane beze změny, linka se zapíše do nového očíslovaného savu.</p>
          <button disabled={busy || departureMinutes === null} onClick={write}>
            Zapsat linku
          </button>
          {written && (
            <p className="ok">
              Zapsáno do save/{written}. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave).
            </p>
          )}
        </section>
      )}

      {busy && <p className="muted">Pracuji…</p>}
      {error && <p className="error">{error}</p>}
    </main>
  )
}
