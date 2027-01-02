import { isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { Dispatch, ReactNode, SetStateAction, useEffect, useState } from 'react'
import { call, OfferedLine, OpenedSave, QueuedItem, SaveEntry, Segment } from './api'
import { byName, cityName, countryName } from './cities'
import { clock, duration, nextDeparture, OFFER_DAYS, parseClock, weekday } from './format'
import { Paths } from './paths'
import RouteMap from './RouteMap'
import Select, { Option } from './Select'
import { levelOptions, Ranks, SKILLS } from './skills'
import TourPlanner from './TourPlanner'
import WriteDialog from './WriteDialog'

// The game adds a 15 min stop at every intermediate station (seen on the inserted Poznań line).
const STOP_MINUTES = 15

type SavedRoute = { name: string; cities: string[]; ranks: Ranks }
type Mode = 'offers' | 'segments' | 'search'
type Tab = 'planner' | 'routes' | 'settings'
type Kind = 'line' | 'tour'

type Props = { hidden: boolean; gameSwitch: ReactNode; paths: Paths | null; setPaths: Dispatch<SetStateAction<Paths | null>> }

export default function App({ hidden, gameSwitch, paths, setPaths }: Props) {
  const [saves, setSaves] = useState<SaveEntry[]>([])
  const [savePath, setSavePath] = useState('')
  const [opened, setOpened] = useState<OpenedSave | null>(null)
  const [ranks, setRanks] = useState<Ranks>({ tightSchedule: 0, satisfactionDecrease: 0, lowAcceleration: 0 })
  const [route, setRoute] = useState<Segment[]>([])
  const [start, setStart] = useState('')
  const [next, setNext] = useState<Segment[]>([])
  const [mode, setMode] = useState<Mode>('offers')
  const [target, setTarget] = useState('')
  const [offered, setOffered] = useState<OfferedLine[]>([])
  // A line offered in the save keeps its slot: writing replaces that very offer.
  const [offer, setOffer] = useState<OfferedLine | null>(null)
  const [dbCities, setDbCities] = useState<string[]>([])
  const [savedRoutes, setSavedRoutes] = useState<SavedRoute[]>([])
  const [preview, setPreview] = useState('')
  const [dbUpdate, setDbUpdate] = useState<{ added: number; total: number; saves: number; unreadable: number } | null>(null)
  const [dbRevision, setDbRevision] = useState(0)
  const [departure, setDeparture] = useState('')
  // Days after the save's day; without a choice the next time the clock shows the departure time.
  const [departureDay, setDepartureDay] = useState<number | null>(null)
  const [name, setName] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [written, setWritten] = useState('')
  const [queue, setQueue] = useState<QueuedItem[]>([])
  const [saveName, setSaveName] = useState('')
  const [tab, setTab] = useState<Tab>('planner')
  const [kind, setKind] = useState<Kind>('line')
  const [editSkills, setEditSkills] = useState(false)
  const [writeOpen, setWriteOpen] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState('')

  const fail = (e: unknown) => setError(String(e))

  useEffect(() => {
    if (!isTauri() || writeOpen) return
    const unlisten = listen('open-settings', () => setTab('settings'))
    return () => {
      unlisten.then((stop) => stop())
    }
  }, [writeOpen])

  useEffect(() => {
    if (paths) return
    call<{ ets2Dir: string | null; db: string | null }>('default_paths')
      .then((p) => setPaths((typed) => typed ?? { ets2Dir: p.ets2Dir ?? '', db: p.db ?? '' }))
      .catch(fail)
  }, [paths])

  // The folder can be changed from the trucks too, nothing may be left of the old one.
  useEffect(() => {
    setSaves([])
    setSavePath('')
  }, [paths?.ets2Dir])

  useEffect(() => {
    // Trucks may have written a save in the meantime.
    if (hidden || !paths?.ets2Dir) return
    let current = true
    call<SaveEntry[]>('list_saves', { ets2Dir: paths.ets2Dir })
      .then((list) => {
        if (!current) return
        setSaves(list)
        setSavePath((path) => (list.some((s) => s.path === path) ? path : (list[0]?.path ?? '')))
      })
      .catch((e) => current && fail(e))
    return () => {
      current = false
    }
  }, [paths, hidden])

  useEffect(() => {
    setOpened(null)
    setStart('')
    setOffer(null)
    setRoute([])
    // The queued offers are slots of this save.
    setQueue([])
    setWritten('')
    if (!savePath) return
    setError('')
    setBusy(true)
    call<OpenedSave>('open_save', { save: savePath })
      .then((s) => {
        setOpened(s)
        setDeparture(clock((Math.floor((s.gameTime % 1440) / 60) + 1) * 60))
        setDepartureDay(null)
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


  useEffect(() => {
    setOffered([])
    if (mode !== 'offers' || !start || !savePath) return
    const at = (o: OfferedLine) => nextDeparture(opened?.gameTime ?? 0, o.departure)
    call<OfferedLine[]>('save_lines', { save: savePath, city: start })
      .then((list) => setOffered(list.sort((a, b) => at(a) - at(b))))
      .catch(fail)
  }, [mode, start, savePath, opened])

  const last = route.length ? route[route.length - 1].to : start
  useEffect(() => {
    setNext([])
    if (!last || !paths?.db) return
    call<Segment[]>('segments_from', { db: paths.db, city: last, tightSchedule: ranks.tightSchedule })
      .then((list) => setNext(list.sort((a, b) => byName(a.to, b.to))))
      .catch(fail)
  }, [last, paths?.db, ranks.tightSchedule])

  const lineName = name || (start && route.length ? `${cityName(start)} - ${cityName(route[route.length - 1].to)}` : '')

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
  const departureMinutes = parseClock(departure)
  const now = opened?.gameTime ?? 0
  const dayStart = now - (now % 1440)
  const departureAt =
    departureMinutes === null
      ? null
      : departureDay === null
        ? nextDeparture(now, departureMinutes)
        : dayStart + departureDay * 1440 + departureMinutes
  const expires = now + OFFER_DAYS * 1440
  const arrival = departureAt === null ? null : departureAt + driving
  const dayOptions = Array.from({ length: OFFER_DAYS + 1 }, (_, i) => ({
    value: String(i),
    label: weekday(dayStart + i * 1440),
    hint: ['dnes', 'zítra', 'za 2 dny', 'za 3 dny'][i],
  }))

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

  const refreshDb = async () => {
    setDbUpdate(await call('update_db', { save: savePath, db: paths!.db }))
    setDbRevision((r) => r + 1)
  }

  const updateDb = () =>
    run(async () => {
      setDbUpdate(null)
      await refreshDb()
    })

  const findRoute = () =>
    run(async () => {
      setRoute(await call<Segment[]>('find_route', { db: paths!.db, tightSchedule: ranks.tightSchedule, from: start, to: target }))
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
      setOffer(null)
      setRoute(segments)
      setName(saved.name)
      setTab('planner')
    })

  const saveRoute = () =>
    run(async () => {
      // A saved route is loaded from the database; the offer's segments may not be in it yet.
      if (offer) await refreshDb()
      await call('save_route', { name: lineName, cities: [start, ...route.map((s) => s.to)], ranks })
      setSavedRoutes(await call<SavedRoute[]>('list_routes'))
    })

  const deleteRoute = (routeName: string) =>
    run(async () => {
      await call('delete_route', { name: routeName })
      setSavedRoutes(await call<SavedRoute[]>('list_routes'))
    })

  // An offer of the game is queued once, adding it again replaces it.
  const enqueue = (item: QueuedItem) => setQueue((q) => [...q.filter((i) => !item.slot || i.slot !== item.slot), item])

  const sameItem = (a: QueuedItem, b: QueuedItem) => JSON.stringify({ ...a, label: '' }) === JSON.stringify({ ...b, label: '' })
  const inQueue = (item: QueuedItem) => queue.some((i) => sameItem(i, item))

  const lineItem: QueuedItem | null =
    departureMinutes === null || departureAt === null
      ? null
      : {
          kind: 'line',
          label: lineName,
          cities,
          slot: offer?.slot,
          departure: departureMinutes,
          departureAt,
          arrivalAt: departureAt + driving,
          ranks,
        }

  // The game shows an arrow in a save name as "?"; older saved routes still have one in their name.
  const defaultSaveName = queue.map((i) => i.label).join(' + ').replaceAll('→', '-')

  const write = () =>
    run(async () => {
      if (!paths) return
      const res = await call<{ folder: string }>('write', {
        save: savePath,
        db: paths.db,
        items: queue.map(({ label: _, departureAt: __, arrivalAt: ___, ...item }) => item),
        name: saveName || defaultSaveName,
      })
      setWritten(res.folder)
      setSaves(await call<SaveEntry[]>('list_saves', { ets2Dir: paths.ets2Dir }))
    })

  const cityOption = (c: string): Option => ({ value: c, label: cityName(c), hint: countryName(c) })

  const chooseStart = (city: string) => {
    setStart(city)
    setOffer(null)
    setRoute([])
    setName('')
  }

  const swapEnds = () => {
    chooseStart(target)
    setTarget(start)
  }

  const chooseOffer = (o: OfferedLine) => {
    setOffer(o)
    setRoute(o.segments)
    setRanks(o.ranks)
    setDeparture(clock(o.departure))
    setDepartureDay(null)
    setName('')
  }

  const setRank = (key: keyof Ranks, value: number) => {
    setRanks({ ...ranks, [key]: value })
    if (key !== 'tightSchedule' || !route.length) return
    // Segment times differ per tight schedule level, the route has to be built again.
    run(async () => {
      try {
        setRoute(
          await call<Segment[]>('route', { db: paths!.db, tightSchedule: value, cities, save: savePath, slot: offer?.slot }),
        )
      } catch (e) {
        setRoute([])
        throw e
      }
    })
  }

  const skillsText = (r: Ranks) =>
    SKILLS.filter(({ key }) => r[key])
      .map(({ key, label }) => `${label} ${r[key]}`)
      .join(' · ') || 'bez dovedností'

  const kindSwitch = (
    <div className="segmented">
      <button className={kind === 'line' ? 'on' : ''} onClick={() => setKind('line')}>
        Linka
      </button>
      <button className={kind === 'tour' ? 'on' : ''} onClick={() => setKind('tour')}>
        Zájezd
      </button>
    </div>
  )

  return (
    <div className="app" hidden={hidden}>
      <header className="top">
        {gameSwitch}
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
        <button className={queue.length ? '' : 'secondary'} disabled={!queue.length} onClick={() => setWriteOpen(true)}>
          {queue.length ? `Zapsat do savu (${queue.length})…` : 'K zápisu (0)'}
        </button>
      </header>

      {error && (
        <div className="error-bar">
          {error}
          <button className="link" onClick={() => setError('')}>
            ✕
          </button>
        </div>
      )}

      {opened && paths && (
        <TourPlanner
          hidden={tab !== 'planner' || kind !== 'tour'}
          kindSwitch={kindSwitch}
          opened={opened}
          savePath={savePath}
          db={paths.db}
          dbRevision={dbRevision}
          defaultDeparture={departure}
          busy={busy}
          run={run}
          onAdd={enqueue}
          inQueue={inQueue}
        />
      )}

      {tab === 'planner' && (kind === 'line' || !opened || !paths) && (
        <div className="work">
          <aside className="panel">
            <div className="scroll">
              {!opened && <p className="muted">{busy ? 'Načítám save…' : 'Vyber save nahoře.'}</p>}
              {opened && (
                <>
                  <p className="muted small">
                    Herní čas savu: {weekday(opened.gameTime)} {clock(opened.gameTime % 1440)}
                  </p>
                  {kindSwitch}
                  <div className="segmented">
                    <button className={mode === 'offers' ? 'on' : ''} onClick={() => setMode('offers')}>
                      Nabídky hry
                    </button>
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
                      <p className="muted small">Změna jízdních řádů přepočítá časy úseků z databáze, když tam úsek chybí, trasu smaže.</p>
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
                      <button
                        className="link swap"
                        disabled={!target || !opened.cities.includes(target) || !dbCities.includes(start)}
                        title={
                          target && !opened.cities.includes(target)
                            ? `V tomto savu nemá ${cityName(target)} linku, kterou jde nahradit.`
                            : 'Prohodit Odkud a Kam'
                        }
                        aria-label="Prohodit Odkud a Kam"
                        onClick={swapEnds}
                      >
                        ⇅
                      </button>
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

                  {mode === 'offers' && start && offered.length === 0 && !busy && (
                    <p className="muted small">Hra teď v tomto městě žádnou linku nenabízí.</p>
                  )}
                  {mode === 'offers' && offered.length > 0 && (
                    <>
                      <h3>Linky, které hra teď ve městě nabízí</h3>
                      {offered.map((o) => (
                        <button
                          key={o.slot}
                          className={o.slot === offer?.slot ? 'option on' : 'option'}
                          onMouseEnter={() => setPreview(o.segments[o.segments.length - 1].to)}
                          onMouseLeave={() => setPreview('')}
                          onClick={() => chooseOffer(o)}
                        >
                          <span>
                            {o.segments.map((s) => cityName(s.to)).join(' → ')}
                            <br />
                            <span className="muted small">
                              odjezd {weekday(nextDeparture(opened.gameTime, o.departure))} {clock(o.departure)} · {skillsText(o.ranks)}
                            </span>
                          </span>
                          <span className="muted small">
                            {o.segments.reduce((sum, s) => sum + s.distance, 0)} km ·{' '}
                            {duration(o.segments.reduce((sum, s) => sum + s.time, 0) + (o.segments.length - 1) * STOP_MINUTES)}
                          </span>
                        </button>
                      ))}
                    </>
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
                            {i === route.length - 1 && arrival !== null ? ` · příjezd ${weekday(arrival)} ${clock(arrival)}` : ''}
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

                  {route.length > 0 && (
                    <>
                      <label>
                        Odjezd
                        <span className="row">
                          <Select
                            value={departureAt === null ? '' : String(Math.floor((departureAt - dayStart) / 1440))}
                            options={dayOptions}
                            onChange={(v) => setDepartureDay(+v)}
                          />
                          <input value={departure} onChange={(e) => setDeparture(e.target.value)} placeholder="11:00" />
                        </span>
                      </label>
                      {departureAt !== null && departureAt < now && <p className="warn small">Odjezd je dřív než herní čas savu.</p>}
                      {departureAt !== null && departureAt > expires && (
                        <p className="warn small">
                          Nabídka v savu vyprší {weekday(expires)} {clock(expires)}, dřív než odjezd.
                        </p>
                      )}
                      <label>
                        Název
                        <input
                          value={name}
                          onChange={(e) => setName(e.target.value)}
                          placeholder={`${cityName(start)} - ${cityName(route[route.length - 1].to)}`}
                        />
                      </label>
                    </>
                  )}

                  {start && mode !== 'offers' && (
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
                  {arrival !== null && (
                    <div>
                      <b>
                        {weekday(arrival)} {clock(arrival)}
                      </b>
                      <span>příjezd</span>
                    </div>
                  )}
                </div>
                <div className="actions">
                  <button disabled={!lineItem || inQueue(lineItem)} onClick={() => lineItem && enqueue(lineItem)}>
                    {lineItem && inQueue(lineItem) ? 'V zápisu ✓' : 'Přidat do zápisu'}
                  </button>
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
                {dbUpdate.unreadable ? `, ${dbUpdate.unreadable} nešlo přečíst` : ''}.
              </p>
            )}
          </div>
        </div>
      )}

      {writeOpen && opened && (
        <WriteDialog
          items={queue}
          onRemove={(index) => setQueue(queue.filter((_, i) => i !== index))}
          name={saveName || defaultSaveName}
          onName={setSaveName}
          busy={busy}
          written={written}
          onWrite={write}
          onClose={() => {
            setWriteOpen(false)
            if (written) {
              setQueue([])
              setSaveName('')
              setWritten('')
            }
          }}
        />
      )}
    </div>
  )
}
