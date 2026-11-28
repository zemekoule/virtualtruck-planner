import { useEffect, useState } from 'react'
import { call, OpenedSave, SaveEntry, Segment } from './api'
import { byName, cityName, countryName } from './cities'
import RouteMap from './RouteMap'
import Select, { Option } from './Select'

const clock = (minutes: number) => `${Math.floor(minutes / 60) % 24}:${String(minutes % 60).padStart(2, '0')}`
const duration = (minutes: number) => (minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`)
// The game adds a 15 min stop at every intermediate station (seen on the inserted Poznań line).
const STOP_MINUTES = 15

type Paths = { ets2Dir: string; db: string }
type Ranks = { tightSchedule: number; satisfactionDecrease: number; lowAcceleration: number }
type SavedRoute = { name: string; cities: string[]; ranks: Ranks }
type Mode = 'segments' | 'search'
type Tab = 'planner' | 'routes' | 'settings'

// Which skill each rank stands for is inferred from the names in skills.data; only the time effect of tight_schedule_rank is verified.
const SKILLS: { key: keyof Ranks; label: string }[] = [
  { key: 'tightSchedule', label: 'Náročné jízdní řády' },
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
  const [mode, setMode] = useState<Mode>('segments')
  const [target, setTarget] = useState('')
  const [dbCities, setDbCities] = useState<string[]>([])
  const [savedRoutes, setSavedRoutes] = useState<SavedRoute[]>([])
  const [preview, setPreview] = useState('')
  const [dbUpdate, setDbUpdate] = useState<{ added: number; total: number; saves: number; binary: number } | null>(null)
  const [departure, setDeparture] = useState('')
  const [name, setName] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [written, setWritten] = useState('')
  const [tab, setTab] = useState<Tab>('planner')
  const [editSkills, setEditSkills] = useState(false)
  const [writeOpen, setWriteOpen] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState('')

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

  useEffect(() => {
    call<SavedRoute[]>('list_routes').then(setSavedRoutes).catch(fail)
  }, [])

  useEffect(() => {
    if (mode !== 'search' || !paths?.db) return
    call<string[]>('db_cities', { db: paths.db, tightSchedule: ranks.tightSchedule })
      .then((list) => setDbCities(list.sort(byName)))
      .catch(fail)
  }, [mode, paths?.db, ranks.tightSchedule])


  const last = route.length ? route[route.length - 1].to : start
  useEffect(() => {
    setNext([])
    if (!last || !paths?.db) return
    call<Segment[]>('segments_from', { db: paths.db, city: last, tightSchedule: ranks.tightSchedule })
      .then((list) => setNext(list.sort((a, b) => byName(a.to, b.to))))
      .catch(fail)
  }, [last, paths?.db, ranks.tightSchedule])

  const lineName = name || (start && route.length ? `${cityName(start)} → ${cityName(route[route.length - 1].to)}` : '')

  const cities = [start, ...route.map((s) => s.to)]
  const routeSaved = savedRoutes.some(
    (r) =>
      r.name === lineName &&
      r.cities.join() === cities.join() &&
      SKILLS.every(({ key }) => r.ranks[key] === ranks[key]),
  )
  const visited = new Set([start, ...route.map((s) => s.to)])
  const distance = route.reduce((sum, s) => sum + s.distance, 0)
  const driving = route.reduce((sum, s) => sum + s.time, 0) + Math.max(route.length - 1, 0) * STOP_MINUTES
  const departureMinutes = (() => {
    const m = departure.match(/^(\d{1,2}):(\d{2})$/)
    return m && +m[1] < 24 && +m[2] < 60 ? +m[1] * 60 + +m[2] : null
  })()

  async function run(task: () => Promise<void>) {
    setError('')
    setBusy(true)
    try {
      await task()
    } catch (e) {
      fail(e)
    } finally {
      setBusy(false)
    }
  }

  const updateDb = () =>
    run(async () => {
      setDbUpdate(null)
      setDbUpdate(await call('update_db', { save: savePath, db: paths!.db }))
    })

  const findRoute = () =>
    run(async () => {
      setRoute(await call<Segment[]>('find_route', { db: paths!.db, tightSchedule: ranks.tightSchedule, from: start, to: target }))
      setWritten('')
    })

  const loadRoute = (saved: SavedRoute) =>
    run(async () => {
      if (!opened) return
      if (!opened.cities.includes(saved.cities[0])) {
        throw `V tomto savu nemá ${cityName(saved.cities[0])} linku, kterou jde nahradit.`
      }
      const segments = await call<Segment[]>('route', { db: paths!.db, tightSchedule: saved.ranks.tightSchedule, cities: saved.cities })
      setRanks(saved.ranks)
      setStart(saved.cities[0])
      setRoute(segments)
      setWritten('')
      setName(saved.name)
      setTab('planner')
    })

  const saveRoute = () =>
    run(async () => {
      await call('save_route', { name: lineName, cities: [start, ...route.map((s) => s.to)], ranks })
      setSavedRoutes(await call<SavedRoute[]>('list_routes'))
    })

  const deleteRoute = (routeName: string) =>
    run(async () => {
      await call('delete_route', { name: routeName })
      setSavedRoutes(await call<SavedRoute[]>('list_routes'))
    })

  const write = () =>
    run(async () => {
      if (!paths || departureMinutes === null) return
      const res = await call<{ folder: string }>('write_line', {
        save: savePath,
        db: paths.db,
        cities: [start, ...route.map((s) => s.to)],
        departure: departureMinutes,
        ranks,
        name: lineName,
      })
      setWritten(res.folder)
      setSaves(await call<SaveEntry[]>('list_saves', { ets2Dir: paths.ets2Dir }))
    })

  useEffect(() => {
    if (!writeOpen) return
    const close = (e: KeyboardEvent) => e.key === 'Escape' && setWriteOpen(false)
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [writeOpen])

  const cityOption = (c: string): Option => ({ value: c, label: cityName(c), hint: countryName(c) })
  const levelOptions: Option[] = LEVELS.map((level, i) => ({ value: String(i), label: `${i} – ${level}` }))

  const chooseStart = (city: string) => {
    setStart(city)
    setRoute([])
    setName('')
    setWritten('')
  }

  const setRank = (key: keyof Ranks, value: number) => {
    setRanks({ ...ranks, [key]: value })
    // Segment times differ per tight schedule level, the route has to be built again.
    if (key === 'tightSchedule') setRoute([])
    setWritten('')
  }

  return (
    <div className="app">
      <header className="top">
        <h1>Plánovač linek</h1>
        <nav className="tabs">
          <button className={tab === 'planner' ? 'on' : ''} onClick={() => setTab('planner')}>
            Plánovač
          </button>
          <button className={tab === 'routes' ? 'on' : ''} onClick={() => setTab('routes')}>
            Uložené trasy ({savedRoutes.length})
          </button>
          <button className={tab === 'settings' ? 'on' : ''} onClick={() => setTab('settings')}>
            Nastavení
          </button>
        </nav>
        <label className="save">
          <span>Save</span>
          <Select
            value={savePath}
            onChange={setSavePath}
            options={saves.map((s) => ({
              value: s.path,
              label: s.folder + (s.name ? ` – ${s.name}` : ''),
              hint: new Date(s.modified * 1000).toLocaleString('cs'),
            }))}
          />
        </label>
      </header>

      {error && (
        <div className="error-bar">
          {error}
          <button className="link" onClick={() => setError('')}>
            ✕
          </button>
        </div>
      )}

      {tab === 'planner' && (
        <div className="work">
          <aside className="panel">
            <div className="scroll">
              {!opened && <p className="muted">{busy ? 'Načítám save…' : 'Vyber save nahoře.'}</p>}
              {opened && (
                <>
                  <p className="muted small">
                    Herní čas savu: den {Math.floor(opened.gameTime / 1440) + 1}, {clock(opened.gameTime % 1440)}
                  </p>
                  <div className="segmented">
                    <button className={mode === 'segments' ? 'on' : ''} onClick={() => setMode('segments')}>
                      Po úsecích
                    </button>
                    <button className={mode === 'search' ? 'on' : ''} onClick={() => setMode('search')}>
                      Odkud–kam
                    </button>
                  </div>

                  <div className="chips">
                    {SKILLS.map(({ key, label }) => (
                      <span key={key} className={ranks[key] ? 'chip set' : 'chip'}>
                        {label}: {ranks[key]}
                      </span>
                    ))}
                    <button className="link" onClick={() => setEditSkills(!editSkills)}>
                      {editSkills ? 'hotovo' : 'upravit'}
                    </button>
                  </div>
                  {editSkills && (
                    <div className="skills">
                      {SKILLS.map(({ key, label }) => (
                        <label key={key}>
                          {label}
                          <Select value={String(ranks[key])} options={levelOptions} onChange={(v) => setRank(key, +v)} />
                        </label>
                      ))}
                      <p className="muted small">Změna jízdních řádů smaže trasu, časy úseků se liší.</p>
                    </div>
                  )}

                  <label>
                    Odkud
                    <Select
                      value={start}
                      onChange={chooseStart}
                      placeholder="Vyber město"
                      options={[...opened.cities].sort(byName).map(cityOption)}
                    />
                  </label>

                  {mode === 'search' && start && (
                    <div className="search">
                      <label>
                        Kam
                        <Select
                          value={target}
                          onChange={setTarget}
                          placeholder="Vyber město"
                          options={dbCities.filter((c) => c !== start).map(cityOption)}
                        />
                      </label>
                      <button disabled={!target || busy} onClick={findRoute}>
                        Najít nejrychlejší trasu
                      </button>
                    </div>
                  )}

                  {start && (
                    <ul className="stops">
                      <li>
                        <span className="dot" />
                        {cityName(start)} <span className="muted small">{countryName(start)}</span>
                      </li>
                      {route.map((s, i) => (
                        <li key={s.to}>
                          <span className="dot" />
                          {cityName(s.to)}
                          <span className="muted small">
                            {s.distance} km · {duration(s.time)}
                            {s.ferry_time ? ` · trajekt ${duration(s.ferry_time)}` : ''}
                          </span>
                          {i === route.length - 1 && (
                            <button className="link remove" title="Odebrat zastávku" onClick={() => setRoute(route.slice(0, -1))}>
                              ✕
                            </button>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}

                  {start && (
                    <>
                      <h3>Další zastávka z {cityName(last)}</h3>
                      {next.length === 0 && <p className="muted small">Z tohoto města nevede v databázi žádný úsek.</p>}
                      {next.map((s) => (
                        <button
                          key={s.to}
                          className="option"
                          disabled={visited.has(s.to)}
                          onMouseEnter={() => setPreview(s.to)}
                          onMouseLeave={() => setPreview('')}
                          onClick={() => {
                            setRoute([...route, s])
                            setPreview('')
                            setWritten('')
                          }}
                        >
                          <span>
                            {cityName(s.to)} <span className="muted small">{countryName(s.to)}</span>
                          </span>
                          <span className="muted small">
                            {s.distance} km · {duration(s.time)}
                          </span>
                        </button>
                      ))}
                    </>
                  )}
                </>
              )}
            </div>

            {route.length > 0 && (
              <footer className="foot">
                <div className="summary">
                  <div>
                    <b>{route.length + 1}</b>
                    <span>zastávek</span>
                  </div>
                  <div>
                    <b>{distance} km</b>
                    <span>vzdálenost</span>
                  </div>
                  <div>
                    <b>{duration(driving)}</b>
                    <span>jízdní řád</span>
                  </div>
                </div>
                <div className="actions">
                  <button onClick={() => setWriteOpen(true)}>Zapsat do savu…</button>
                  <button className="secondary" disabled={busy || !lineName || routeSaved} onClick={saveRoute}>
                    {routeSaved ? 'Uloženo' : 'Uložit trasu'}
                  </button>
                </div>
              </footer>
            )}
          </aside>

          <section className="map-area">
            {start ? (
              <RouteMap cities={cities} preview={preview || (mode === 'search' ? target : '')} />
            ) : (
              <div className="empty muted">Vyber výchozí město, mapa ukáže trasu.</div>
            )}
          </section>
        </div>
      )}

      {tab === 'routes' && (
        <div className="page">
          {savedRoutes.length === 0 && <p className="muted">Zatím žádné uložené trasy. Ulož trasu v Plánovači.</p>}
          {savedRoutes.map((r) => (
            <div key={r.name} className="card route-card">
              <div>
                <b>{r.name}</b>
                <p className="muted small">
                  {r.cities.map(cityName).join(' → ')}
                  <br />
                  {SKILLS.map(({ key, label }) => `${label}: ${r.ranks[key]}`).join(' · ')}
                </p>
              </div>
              <div className="actions">
                <button disabled={busy || !opened} onClick={() => loadRoute(r)}>
                  Načíst
                </button>
                {confirmDelete === r.name ? (
                  <>
                    <span className="confirm">Opravdu smazat?</span>
                    <button
                      className="danger"
                      disabled={busy}
                      onClick={() => {
                        deleteRoute(r.name)
                        setConfirmDelete('')
                      }}
                    >
                      Smazat
                    </button>
                    <button className="secondary" onClick={() => setConfirmDelete('')}>
                      Ne
                    </button>
                  </>
                ) : (
                  <button className="secondary" disabled={busy} onClick={() => setConfirmDelete(r.name)}>
                    Smazat
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      {tab === 'settings' && (
        <div className="page">
          <div className="card">
            <label>
              Složka ETS2
              <input value={paths?.ets2Dir ?? ''} onChange={(e) => setPaths({ db: paths?.db ?? '', ets2Dir: e.target.value })} />
            </label>
            <label>
              Databáze linek
              <input value={paths?.db ?? ''} onChange={(e) => setPaths({ ets2Dir: paths?.ets2Dir ?? '', db: e.target.value })} />
            </label>
          </div>
          <div className="card">
            <h3>Databáze linek</h3>
            <p className="muted small">Načte nové nabídky linek ze všech savů profilu vybraného savu.</p>
            <button disabled={busy || !savePath || !paths?.db} onClick={updateDb}>
              {busy ? 'Aktualizuji…' : 'Aktualizovat databázi'}
            </button>
            {dbUpdate && (
              <p className="ok">
                Přidáno {dbUpdate.added} nových nabídek, v databázi je jich {dbUpdate.total}. Prošlo {dbUpdate.saves} savů
                {dbUpdate.binary ? `, ${dbUpdate.binary} v binárním formátu přeskočeno` : ''}.
              </p>
            )}
          </div>
        </div>
      )}

      {writeOpen && (
        <div className="overlay" onClick={() => setWriteOpen(false)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <h2>Zapsat do savu</h2>
            <p className="muted small">
              {cityName(start)} → {cityName(route[route.length - 1]?.to ?? '')} · {route.length + 1} zastávek · {distance} km
            </p>
            <label>
              Odjezd
              <input value={departure} onChange={(e) => setDeparture(e.target.value)} placeholder="11:00" />
            </label>
            <label>
              Název savu
              <input value={lineName} onChange={(e) => setName(e.target.value)} />
            </label>
            <p className="muted small">Hra musí být zavřená. Původní save zůstane beze změny, linka se zapíše do nového očíslovaného savu.</p>
            {written ? (
              <>
                <p className="ok">Zapsáno do save/{written}. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave).</p>
                <div className="actions">
                  <button onClick={() => setWriteOpen(false)}>Zavřít</button>
                </div>
              </>
            ) : (
              <div className="actions">
                <button disabled={busy || departureMinutes === null} onClick={write}>
                  {busy ? 'Zapisuji…' : 'Zapsat linku'}
                </button>
                <button className="secondary" onClick={() => setWriteOpen(false)}>
                  Zrušit
                </button>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  )
}
