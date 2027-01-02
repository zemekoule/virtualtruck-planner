import { isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { Dispatch, ReactNode, SetStateAction, useEffect, useRef, useState } from 'react'
import { call, Cargo, Load, NewJob, OpenedFreightSave, Place, QueuedJob, SaveEntry, Target, WrittenJobs } from './api'
import { clock, companyName, dayCount, duration, jobDays, URGENCY, weekday } from './format'
import FreightWriteDialog from './FreightWriteDialog'
import { Game, UNITS } from './units'
import { CarriedIcon, LoadedIcon, UnloadedIcon } from './icons'
import JobList from './JobList'
import Toggle from './Toggle'
import { Paths } from './paths'
import Select from './Select'
import { bodyName, trailerLabels } from './trailers'

type Tab = 'planner' | 'settings'
type Learned = { added: number; total: number; saves: number; unreadable: number }

type DirKey = 'ets2GameDir' | 'atsDir' | 'atsGameDir'

const INSTALL_DIR: Record<Game, DirKey> = { eut2: 'ets2GameDir', ats: 'atsGameDir' }

function loadDir(key: DirKey): string | null {
  try {
    return localStorage.getItem(key) || null
  } catch {
    return null
  }
}

function storeDir(key: DirKey, dir: string) {
  try {
    localStorage.setItem(key, dir)
  } catch {
    // The folder is a convenience only.
  }
}

const placeName = (p: Place) => `${p.city} – ${companyName(p)}`
const visits = (p: Place) => (
  <>
    {p.loaded && <LoadedIcon />}
    {p.unloaded && <UnloadedIcon />}
  </>
)
const cityOf = (id: string) => id.split('.')[1]

/** Every city of the companies once, in their order. */
function cityOptions(places: Place[], hint: (first: Place) => string) {
  const first = new Map<string, Place>()
  for (const p of places) if (!first.has(cityOf(p.id))) first.set(cityOf(p.id), p)
  return [...first].map(([value, p]) => ({ value, label: p.city, hint: hint(p) }))
}
// A profile can exist both locally and in Steam Cloud under one name.
const profileName = (s: SaveEntry) => (s.path.includes('steam_profiles') ? `${s.profile} (Steam)` : s.profile)

type Props = {
  game: Game
  hidden: boolean
  gameSwitch: ReactNode
  /** ETS2 keeps its folder together with the buses. */
  shared?: { paths: Paths | null; setPaths: Dispatch<SetStateAction<Paths | null>> }
}

export default function Freight({ game, hidden, gameSwitch, shared }: Props) {
  const { distance, unit, unitName, maxDistance, mass, zone, km: toKm } = UNITS[game]
  const distanceText = (t: Target) => (t.km === null ? 'vzdálenost neznáme' : `${t.exact ? '' : 'asi '}${distance(t.km)} ${unit}${t.ferryTime ? ', trajekt' : ''}`)
  // null until the default folder is known, an emptied field stays empty.
  const [ownDir, setOwnDir] = useState(() => loadDir('atsDir'))
  const dir = shared ? (shared.paths?.ets2Dir ?? null) : ownDir
  const setDir = (dir: string) => (shared ? shared.setPaths({ db: shared.paths?.db ?? '', ets2Dir: dir }) : setOwnDir(dir))
  const [gameDir, setGameDir] = useState(() => loadDir(INSTALL_DIR[game]))
  // The pictures of cargo and the folder they were read from.
  const [pictures, setPictures] = useState<{ dir: string; icons: Record<string, string> } | null>(null)
  const [saves, setSaves] = useState<SaveEntry[]>([])
  const [savePath, setSavePath] = useState('')
  const [opened, setOpened] = useState<OpenedFreightSave | null>(null)
  const [sources, setSources] = useState<Place[]>([])
  const [sourceCity, setSourceCity] = useState('')
  const [source, setSource] = useState('')
  const [cargoes, setCargoes] = useState<Cargo[]>([])
  const [cargo, setCargo] = useState('')
  const [targets, setTargets] = useState<Target[]>([])
  const [targetCity, setTargetCity] = useState('')
  const [target, setTarget] = useState('')
  const [loads, setLoads] = useState<Load[]>([])
  const [trailer, setTrailer] = useState('')
  const [urgency, setUrgency] = useState(0)
  // The distance typed by the player instead of the known or estimated one.
  const [typedDistance, setTypedDistance] = useState<string | null>(null)
  const [queue, setQueue] = useState<QueuedJob[]>([])
  // The queued job loaded back into the form.
  const [editing, setEditing] = useState<number | null>(null)
  const [hideVisited, setHideVisited] = useState(false)
  const [hideCarried, setHideCarried] = useState(false)
  const [tab, setTab] = useState<Tab>('planner')
  // Raised when the form is filled from a planned job, so that its trailer is found even for the same places.
  const [formRevision, setFormRevision] = useState(0)
  const editedTrailer = useRef<{ variant: string; definition: string } | null>(null)
  const [distancesRevision, setDistancesRevision] = useState(0)
  const [checkRevision, setCheckRevision] = useState(0)
  // Whether a changed save would take something from the player.
  const planning = useRef(false)
  // What is chosen by the time a check of the save gets its answer.
  const latest = useRef({ savePath, opened })
  latest.current = { savePath, opened }
  const [learned, setLearned] = useState<Learned | null>(null)
  const [saveName, setSaveName] = useState('')
  const [writeOpen, setWriteOpen] = useState(false)
  const [checked, setChecked] = useState(false)
  const [writing, setWriting] = useState(false)
  const [written, setWritten] = useState<WrittenJobs | null>(null)
  const [error, setError] = useState('')
  // Several commands can run at once, a finished one must not unlock the dialog of a running write.
  const [pending, setPending] = useState(0)
  const busy = pending > 0

  const fail = (e: unknown) => setError(String(e))

  /** Work the player did not ask for directly leaves the shown error alone. */
  async function track(task: () => Promise<void>, wanted = () => true) {
    setPending((n) => n + 1)
    try {
      await task()
    } catch (e) {
      if (wanted()) fail(e)
    } finally {
      setPending((n) => n - 1)
    }
  }

  const run = (task: () => Promise<void>) => {
    setError('')
    return track(task)
  }

  useEffect(() => {
    if (!isTauri() || writeOpen) return
    const unlisten = listen('open-settings', () => setTab('settings'))
    return () => {
      unlisten.then((stop) => stop())
    }
  }, [writeOpen])

  useEffect(() => {
    if (dir !== null && gameDir !== null) return
    call<Record<DirKey | 'ets2Dir' | 'db', string | null>>('default_paths')
      .then((p) => {
        if (shared) shared.setPaths((typed) => typed ?? { ets2Dir: p.ets2Dir ?? '', db: p.db ?? '' })
        else setOwnDir((typed) => typed ?? p.atsDir ?? '')
        setGameDir((d) => d ?? p[INSTALL_DIR[game]] ?? '')
      })
      .catch(fail)
  }, [dir, gameDir])

  // Only a folder typed by the player is kept, the game found by the planner can move.
  const chooseGameDir = (dir: string) => {
    storeDir(INSTALL_DIR[game], dir)
    setGameDir(dir)
  }

  const icons = pictures && pictures.dir === gameDir ? pictures.icons : null
  const showsIcons = !!source || queue.length > 0 || tab === 'settings'

  // Reading the pictures would hold up the saves, so it waits until they are to be seen. Everything works without them.
  useEffect(() => {
    // Nothing found can mean a disconnected disk, so another opening of a tab tries again.
    if (!showsIcons || gameDir === null || (icons && Object.keys(icons).length)) return
    let current = true
    // The folder may be just being typed.
    const wait = setTimeout(
      () =>
        call<Record<string, string>>('cargo_icons', { game, gameDir })
          .catch(() => ({}))
          .then((found) => current && setPictures({ dir: gameDir, icons: found })),
      tab === 'settings' ? 500 : 0,
    )
    return () => {
      current = false
      clearTimeout(wait)
    }
  }, [showsIcons, gameDir, tab])

  useEffect(() => {
    if (dir !== null && !shared) storeDir('atsDir', dir)
    // The folder can be changed from the buses too, nothing may be left of the old one.
    setSaves([])
    setSavePath('')
  }, [dir])

  useEffect(() => {
    // The other window of the game may have written a save in the meantime.
    if (hidden || dir === null) return
    let current = true
    call<SaveEntry[]>('list_saves', { ets2Dir: dir })
      .then((list) => {
        if (!current) return
        setSaves(list)
        setSavePath((current) => (list.some((s) => s.path === current) ? current : (list[0]?.path ?? '')))
      })
      .catch((e) => current && fail(e))
    return () => {
      current = false
    }
  }, [dir, hidden])

  /** Loads what a choice needs; the answer is dropped when the choice has changed. */
  const fetchFor = (task: (wanted: () => boolean) => Promise<void>) => {
    let current = true
    track(() => task(() => current), () => current)
    return () => {
      current = false
    }
  }

  const byName = (list: Cargo[]) => list.sort((a, b) => a.name.localeCompare(b.name, 'cs'))
  const byDistance = (list: Target[]) => list.sort((a, b) => (a.km ?? Infinity) - (b.km ?? Infinity))

  const clearTarget = () => {
    setTargetCity('')
    setTarget('')
    setTypedDistance(null)
  }

  const resetPlan = () => {
    setSourceCity('')
    chooseSource('')
    // The queued jobs take slots of this save.
    setQueue([])
    setEditing(null)
    setUrgency(0)
    setSaveName('')
    setWritten(null)
    setWriteOpen(false)
  }

  useEffect(() => {
    setOpened(null)
    resetPlan()
    if (!savePath) return
    return fetchFor(async (wanted) => {
      const save = await call<OpenedFreightSave>('freight_open', { game, save: savePath })
      if (wanted()) setOpened(save)
    })
  }, [savePath])

  // A save rewritten in place is another save: the plan was made for the old one. Tells whether that happened.
  const followSave = async (wanted = () => true) => {
    const save = await call<OpenedFreightSave>('freight_open', { game, save: savePath })
    const before = latest.current.opened
    if (!wanted() || latest.current.savePath !== savePath) return false
    if (before && save.savedAt === before.savedAt && save.gameTime === before.gameTime) return false
    if (before) resetPlan()
    setError(before && planning.current ? 'Save se mezitím změnil, plánování proto začíná znovu.' : '')
    latest.current.opened = save
    setOpened(save)
    return !!before
  }

  // An unreadable save is reported by the next thing the player does with it.
  const followQuietly = () => {
    let current = true
    followSave(() => current).catch(() => {})
    return () => {
      current = false
    }
  }

  useEffect(() => {
    // The result of a write stays on screen, the save is looked at once it is closed.
    if (!savePath || writing || written) return
    let cancel = () => {}
    const onFocus = () => {
      cancel()
      cancel = followQuietly()
    }
    window.addEventListener('focus', onFocus)
    return () => {
      cancel()
      window.removeEventListener('focus', onFocus)
    }
  }, [opened, savePath, writing, written])

  // What the player confirms has to be what gets written, so writing waits for a look at the save.
  useEffect(() => {
    setChecked(false)
    if (!writeOpen) return opened ? followQuietly() : undefined
    return fetchFor(async (wanted) => {
      if (await followSave(wanted)) return
      await refreshQueue(wanted)
      if (wanted()) setChecked(true)
    })
  }, [writeOpen, checkRevision])

  const retryCheck = () => {
    setError('')
    setCheckRevision((r) => r + 1)
  }

  // A city with a single company needs no second choice.
  const onlyIn = (places: Place[], city: string) => {
    const there = places.filter((p) => cityOf(p.id) === city && !p.hidden)
    return there.length === 1 ? there[0].id : ''
  }

  const chooseSourceCity = (city: string) => {
    setSourceCity(city)
    chooseSource(onlyIn(sources, city))
  }

  const chooseTargetCity = (city: string) => {
    setTargetCity(city)
    chooseTarget(onlyIn(targets, city))
  }

  // The lists of another company must not serve the new one while its own are on the way.
  const switchSource = (id: string) => {
    // Clearing also comes from a check of the save started with another company chosen.
    if (id && id === source) return
    setSource(id)
    setCargoes([])
    setTargets([])
  }

  const chooseSource = (id: string) => {
    setError('')
    switchSource(id)
    setCargo('')
    clearTarget()
  }

  const chooseTarget = (id: string) => {
    setError('')
    setTarget(id)
    setTypedDistance(null)
  }

  const shownTarget = useRef({ id: target, city: targetCity })
  shownTarget.current = { id: target, city: targetCity }

  const skip = { skipVisited: hideVisited, skipCarried: hideCarried }

  useEffect(() => {
    if (!opened) {
      setSources([])
      return
    }
    return fetchFor(async (wanted) => {
      const list = await call<Place[]>('freight_sources', { game, save: savePath, ...skip })
      if (wanted()) setSources(list.sort((a, b) => placeName(a).localeCompare(placeName(b), 'cs')))
    })
  }, [opened, distancesRevision, hideVisited, hideCarried])

  // Cargo and target can be chosen in any order, each narrows the other down.
  useEffect(() => {
    if (!source) {
      setCargoes([])
      return
    }
    return fetchFor(async (wanted) => {
      const list = await call<Cargo[]>('freight_cargo', { game, save: savePath, source, target, ...skip })
      if (!wanted()) return
      setCargoes(byName(list))
      setCargo((c) => (list.some((g) => g.id === c) ? c : ''))
    })
  }, [savePath, source, target, distancesRevision, hideVisited, hideCarried])

  useEffect(() => {
    if (!source) {
      setTargets([])
      return
    }
    return fetchFor(async (wanted) => {
      const list = await call<Target[]>('freight_targets', { game, save: savePath, source, cargo, ...skip })
      if (!wanted()) return
      setTargets(byDistance(list))
      // The player may have chosen the target while the list was on its way.
      const now = shownTarget.current
      if (now.city && !list.some((t) => (now.id ? t.id === now.id : cityOf(t.id) === now.city))) clearTarget()
    })
  }, [savePath, source, cargo, distancesRevision, hideVisited, hideCarried])

  useEffect(() => {
    setLoads([])
    setTrailer('')
    if (!source || !cargo || !target) return
    return fetchFor(async (wanted) => {
      const list = await call<Load[]>('freight_trailers', { game, save: savePath, source, target, cargo })
      if (!wanted()) return
      const edited = editedTrailer.current
      editedTrailer.current = null
      const kept = edited ? list.findIndex((l) => l.variant === edited.variant && l.definition === edited.definition) : -1
      setLoads(list)
      // The save needs a certain trailer, the game picks it for its own offers too.
      if (list.length) setTrailer(String(kept >= 0 ? kept : Math.floor(Math.random() * list.length)))
    })
  }, [savePath, source, cargo, target, formRevision])

  // Planned jobs follow what the game knows by now, the save gets it too; a distance of the player's stays.
  const refreshQueue = async (wanted: () => boolean) => {
    const fresh = await Promise.all(
      queue.map(async (q) => {
        const list = await call<Target[]>('freight_targets', { game, save: savePath, source: q.job.source, cargo: q.job.cargo })
        const now = list.find((t) => t.id === q.job.target)
        if (!now) return q
        if (q.job.km !== null) return { ...q, ferryTime: now.ferryTime }
        return now.km !== null ? { ...q, shownKm: now.km, ferryTime: now.ferryTime, estimated: !now.exact } : q
      }),
    )
    // Jobs may have been changed in the meantime.
    if (wanted()) setQueue((current) => current.map((q) => fresh[queue.indexOf(q)] ?? q))
  }

  useEffect(() => {
    if (queue.length) return fetchFor(refreshQueue)
  }, [distancesRevision])

  const learn = () =>
    run(async () => {
      setLearned(null)
      setLearned(await call<Learned>('freight_learn', { game, save: savePath }))
      setDistancesRevision((r) => r + 1)
    })

  const save = saves.find((s) => s.path === savePath)
  const from = sources.find((p) => p.id === source)
  const to = targets.find((p) => p.id === target)
  const load = trailer === '' ? undefined : loads[+trailer]
  const labels = trailerLabels(loads, game)
  const goods = cargoes.find((c) => c.id === cargo)
  const cargoName = goods?.name ?? ''
  // The same name can be two cargoes, loose and in a container for example, or several kinds of cars told apart by their pictures.
  const cargoHint = (c: Cargo) => {
    const namesakes = cargoes.filter((o) => o.name === c.name)
    if (namesakes.length < 2) return undefined
    const body = bodyName(c.bodies[0])
    if (namesakes.filter((o) => bodyName(o.bodies[0]) === body).length < 2) return body
    return !icons || icons[c.id] ? undefined : c.id
  }
  const cargoPicture = (c: Cargo) => (icons && Object.keys(icons).length ? (icons[c.id] ?? '') : undefined)

  const typed = typedDistance === null ? null : /^\d{1,5}$/.test(typedDistance) && +typedDistance > 0 && +typedDistance <= maxDistance ? toKm(+typedDistance) : NaN
  const km = typed ?? to?.km ?? null
  const item: QueuedJob | null =
    from && to && goods && load && km !== null && !Number.isNaN(km)
      ? {
          job: { source, target, cargo, variant: load.variant, definition: load.definition, urgency, km: typed },
          from,
          to,
          cargo: goods.name,
          namesake: goods.namesake,
          load,
          trailer: labels[+trailer],
          shownKm: km,
          ferryTime: to.ferryTime,
          estimated: typed === null && !to.exact,
        }
      : null
  // Targets are sorted by distance, the first one in a city is the nearest.
  const nearestText = (p: Place) => {
    const there = targets.filter((t) => cityOf(t.id) === cityOf(p.id) && !t.hidden)
    if (!there.length) return ''
    return there.length > 1 && there[0].km !== null ? `od ${distance(there[0].km)} ${unit}` : distanceText(there[0])
  }
  const isFull = (p: Place) => queue.filter((q, i) => i !== editing && q.job.source === p.id).length >= p.slots
  const full = !!from && isFull(from)
  const last = queue[queue.length - 1]?.to
  const follows = (p: Place) => !!last && cityOf(p.id) === cityOf(last.id)
  const planned = queue.reduce((sum, q) => sum + distance(q.shownKm), 0)

  // The next job starts where the last one ends, when the company there has something to ship.
  const continueFrom = (place: Place | undefined) => {
    const there = place ? sources.filter((p) => cityOf(p.id) === cityOf(place.id)) : []
    const next = there.find((p) => p.id === place?.id && !isFull(p) && !p.deadEnd)
    setSourceCity(next || there.some((p) => !p.hidden) ? cityOf(there[0].id) : '')
    chooseSource(next?.id ?? '')
  }

  // Drops the job in the form, planned ones stay.
  const startOver = (jobs: QueuedJob[]) => {
    setEditing(null)
    setUrgency(0)
    continueFrom(jobs[jobs.length - 1]?.to)
  }

  const add = () => {
    if (!item) return
    const next = editing === null ? [...queue, item] : queue.map((q, i) => (i === editing ? item : q))
    setQueue(next)
    startOver(next)
  }

  const started = !!cargo || !!targetCity || (last ? sourceCity !== cityOf(last.id) : !!sourceCity)
  planning.current = queue.length > 0 || !!cargo || !!targetCity

  const removeJob = (index: number) => {
    const next = queue.filter((_, i) => i !== index)
    setQueue(next)
    if (index === editing) startOver(next)
    else if (editing !== null && index < editing) setEditing(editing - 1)
  }

  const editJob = (index: number) => {
    const { job } = queue[index]
    editedTrailer.current = job
    setEditing(index)
    setSourceCity(cityOf(job.source))
    switchSource(job.source)
    setCargo(job.cargo)
    setTargetCity(cityOf(job.target))
    setTarget(job.target)
    setUrgency(job.urgency)
    setTypedDistance(job.km === null ? null : String(distance(job.km)))
    setFormRevision((r) => r + 1)
  }

  const days = jobDays(queue.slice(0, editing ?? queue.length))
  const defaultName = queue.map((q) => `${q.from.city} - ${q.to.city}`).join(' + ')

  const write = () =>
    run(async () => {
      setWriting(true)
      try {
        setWritten(
          await call<WrittenJobs>('freight_write', {
            game,
            save: savePath,
            savedAt: opened?.savedAt,
            gameTime: opened?.gameTime,
            jobs: queue.map((q) => q.job),
            name: saveName || defaultName,
          }),
        )
      } catch (e) {
        const dropped = await followSave().catch(() => false)
        const reason = String(e)
        throw dropped && !reason.startsWith('Save se mezitím změnil') ? `${reason} Save se mezitím změnil, plánování proto začíná znovu.` : e
      } finally {
        setWriting(false)
      }
      setSaves(await call<SaveEntry[]>('list_saves', { ets2Dir: dir }))
    })

  return (
    <div className="app" hidden={hidden}>
      <header className="top">
        {gameSwitch}
        <nav className="tabs">
          <button className={tab === 'planner' ? 'on' : ''} onClick={() => setTab('planner')}>
            Zakázka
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
              hint: `${profileName(s)}, ${new Date(s.modified * 1000).toLocaleString('cs')}`,
            }))}
          />
        </label>
        <button
          className={queue.length ? '' : 'secondary'}
          disabled={!queue.length || editing !== null || busy}
          title={editing !== null ? 'Nejdřív dokonči úpravu zakázky.' : undefined}
          onClick={() => {
            setError('')
            setWriteOpen(true)
          }}
        >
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

      {tab === 'planner' && (
        <div className="work">
          <aside className="panel">
            <div className="scroll">
              {!opened && <p className="muted">{busy ? 'Načítám save…' : 'Vyber save nahoře.'}</p>}
              {opened && (
                <>
                  <p className="muted small">
                    Herní čas savu: {weekday(opened.gameTime)} {clock(opened.gameTime % 1440)} ({zone})
                  </p>
                  <div className="toggles">
                    <Toggle on={hideVisited} onChange={setHideVisited}>
                      Skrýt firmy, kde jsem už nakládal <LoadedIcon /> nebo vykládal <UnloadedIcon />
                    </Toggle>
                    <Toggle on={hideCarried} onChange={setHideCarried}>
                      Skrýt náklady, které jsem už vezl <CarriedIcon />
                    </Toggle>
                  </div>
                  <label>
                    Odkud
                    <Select
                      value={sourceCity}
                      onChange={chooseSourceCity}
                      placeholder="Vyber město"
                      options={cityOptions(
                        [...sources.filter(follows), ...sources.filter((p) => !follows(p))].filter(
                          (p) => !p.hidden || cityOf(p.id) === sourceCity,
                        ),
                        (p) =>
                          follows(p) ? `${p.state}, navazuje` : p.state,
                      )}
                    />
                  </label>
                  {sourceCity && (
                    <label>
                      Výchozí firma
                      <Select
                        value={source}
                        onChange={chooseSource}
                        placeholder="Vyber firmu"
                        options={sources
                          .filter((p) => cityOf(p.id) === sourceCity && (!p.hidden || p.id === source))
                          .map((p) => ({ value: p.id, label: companyName(p), icons: visits(p), hint: p.discovered ? '' : 'neobjevená' }))}
                      />
                    </label>
                  )}
                  {source && (
                    <>
                      <p className="muted small">Začni nákladem nebo cílem, druhý seznam se podle toho zúží.</p>
                      <label>
                        Náklad
                        <Select
                          value={cargo}
                          onChange={setCargo}
                          onClear={() => setCargo('')}
                          placeholder="Libovolný náklad"
                          options={cargoes
                            .filter((c) => !c.hidden || c.id === cargo)
                            .map((c) => ({ value: c.id, label: c.name, icons: c.carried && <CarriedIcon />, hint: cargoHint(c), picture: cargoPicture(c) }))}
                        />
                      </label>
                      <label>
                        Kam
                        <Select
                          value={targetCity}
                          onChange={chooseTargetCity}
                          onClear={clearTarget}
                          placeholder="Libovolné město"
                          options={cityOptions(
                            targets.filter((p) => !p.hidden || cityOf(p.id) === targetCity),
                            (p) => [p.state, nearestText(p)].filter(Boolean).join(' · '),
                          )}
                        />
                      </label>
                    </>
                  )}
                  {source && targetCity && (
                    <label>
                      Cílová firma
                      <Select
                        value={target}
                        onChange={chooseTarget}
                        placeholder="Vyber firmu"
                        options={targets
                          .filter((p) => cityOf(p.id) === targetCity && (!p.hidden || p.id === target))
                          .map((p) => ({ value: p.id, label: companyName(p), icons: visits(p), hint: distanceText(p) }))}
                      />
                    </label>
                  )}
                  {to && loads.length > 0 && (
                    <>
                      <label>
                        Návěs, vybraný náhodně
                        <Select
                          value={trailer}
                          onChange={setTrailer}
                          options={loads.map((l, i) => ({ value: String(i), label: labels[i], hint: mass(l.mass) }))}
                        />
                      </label>
                      <label>
                        Naléhavost
                        <Select value={String(urgency)} onChange={(v) => setUrgency(+v)} options={URGENCY.map((label, i) => ({ value: String(i), label }))} />
                      </label>
                      <label>
                        Vzdálenost v {unitName}
                        <input
                          inputMode="numeric"
                          value={typedDistance ?? (to.km === null ? '' : distance(to.km))}
                          onChange={(e) => setTypedDistance(e.target.value)}
                        />
                      </label>
                      {Number.isNaN(typed) && <p className="warn small">Zadej celé číslo od 1 do {maxDistance}.</p>}
                      <p className="muted small">
                        {to.km === null
                          ? 'Tuhle vzdálenost neznáme a z mapy ji nejde spočítat, zadej ji ručně.'
                          : typedDistance !== null
                            ? `Upraveno ručně. ${to.exact ? 'Podle hry' : 'Odhad z mapy'} je to ${distance(to.km)} ${unit}.`
                            : to.exact
                              ? 'Vzdálenost spočítala hra.'
                              : 'Odhad z mapy.'}{' '}
                        {typedDistance !== null && to.km !== null ? (
                          <button className="link" onClick={() => setTypedDistance(null)}>
                            vrátit
                          </button>
                        ) : (
                          'Hra podle ní počítá odměnu.'
                        )}
                        {to.ferryTime > 0 && ` Cestou je trajekt${to.exact ? '' : ' (podle odhadu)'}, ${duration(to.ferryTime)}. Do vzdálenosti se nepočítá.`}
                      </p>
                    </>
                  )}
                </>
              )}
            </div>
            {(started || editing !== null) && (
              <footer className="foot">
                {full && <p className="warn small">Tahle firma už nemá v savu místo pro další zakázku.</p>}
                <div className="actions">
                  <button disabled={!item || full} onClick={add}>
                    {editing === null ? 'Přidat do seznamu' : `Uložit úpravu ${editing + 1}. zakázky`}
                  </button>
                  <button className="secondary" onClick={() => startOver(queue)}>
                    {editing === null ? 'Začít znovu' : 'Zrušit'}
                  </button>
                </div>
              </footer>
            )}
          </aside>

          <section className="map-area plan">
            {queue.length > 0 && (
              <div className="card">
                <h3>
                  Naplánované zakázky, celkem {planned.toLocaleString('cs')} {unit}. Každá další platí déle, aby se stihly ty před ní.
                </h3>
                <JobList game={game} jobs={queue} gameTime={opened?.gameTime ?? 0} icons={icons ?? {}} editing={editing} onEdit={editJob} onRemove={removeJob} />
              </div>
            )}
            {from && to && load ? (
              <div className="card job">
                <div className="job-way">
                  <div>
                    <h2>{from.city}</h2>
                    <span className="muted">
                      {companyName(from)}, {from.state}
                    </span>
                  </div>
                  <div className="distance">
                    {km === null || Number.isNaN(km) ? '?' : `${typed === null && !to.exact ? 'asi ' : ''}${distance(km)} ${unit}`}
                    <br />→
                  </div>
                  <div className="to">
                    <h2>{to.city}</h2>
                    <span className="muted">
                      {companyName(to)}, {to.state}
                    </span>
                  </div>
                </div>
                <div className="summary">
                  <div>
                    <b>{cargoName}</b>
                    <span>náklad</span>
                  </div>
                  <div>
                    <b>{mass(load.mass)}</b>
                    <span>váha nákladu</span>
                  </div>
                  <div>
                    <b>{URGENCY[urgency]}</b>
                    <span>naléhavost</span>
                  </div>
                  <div>
                    <b>{labels[+trailer]}</b>
                    <span>návěs firmy</span>
                  </div>
                  <div>
                    <b>{dayCount(days)}</b>
                    <span>platnost od herního času savu</span>
                  </div>
                </div>
              </div>
            ) : (
              <div className="empty muted">
                {last
                  ? `Naplánuj další zakázku, nebo ty hotové zapiš do savu.${sources.some((p) => follows(p) && !p.hidden) ? ` Město ${last.city} je v seznamu Odkud první.` : ''}`
                  : 'Vyber odkud, co a kam pojedeš. Nabízí se jen to, co ve hře může vzniknout.'}
              </div>
            )}
          </section>
        </div>
      )}

      {tab === 'settings' && (
        <div className="page">
          <div className="card">
            <label>
              {shared ? 'Složka ETS2, společná s autobusy' : 'Složka ATS'}
              <input value={dir ?? ''} onChange={(e) => setDir(e.target.value)} />
            </label>
          </div>
          <div className="card">
            <label>
              Složka s nainstalovanou hrou
              <input value={gameDir ?? ''} onChange={(e) => chooseGameDir(e.target.value)} />
            </label>
            <p className="muted small">
              Planner z ní čte jen obrázky nákladů.{' '}
              {icons && (Object.keys(icons).length ? `Našel jich ${Object.keys(icons).length}.` : 'V téhle složce žádné nenašel, seznam zakázek bude bez nich.')}
            </p>
          </div>
          <div className="card">
            <h3>Databáze vzdáleností</h3>
            <p className="muted small">
              Vzdálenosti mezi firmami, které spočítala sama hra. Z vybraného savu se doplňují samy, tady je načteš ze všech savů profilu.
            </p>
            <button disabled={busy || !savePath} onClick={learn}>
              {busy ? 'Načítám…' : 'Načíst ze všech savů'}
            </button>
            {learned && (
              <p className="ok">
                Přidáno {learned.added.toLocaleString('cs')} vzdáleností, v databázi je jich {learned.total.toLocaleString('cs')}. Prošlo {learned.saves} savů
                {learned.unreadable ? `, ${learned.unreadable} nešlo přečíst` : ''}.
              </p>
            )}
          </div>
        </div>
      )}

      {writeOpen && (
        <FreightWriteDialog
          game={game}
          jobs={queue}
          gameTime={opened?.gameTime ?? 0}
          icons={icons ?? {}}
          onRemove={removeJob}
          profile={save ? profileName(save) : ''}
          name={saveName || defaultName}
          onName={setSaveName}
          busy={writing}
          loading={busy || !checked}
          onRetry={busy || checked ? undefined : retryCheck}
          error={error}
          written={written}
          onWrite={write}
          onClose={() => {
            // The answer of a running write would otherwise show up over the next jobs.
            if (writing) return
            setWriteOpen(false)
            if (written) {
              setQueue([])
              setSaveName('')
              setWritten(null)
            }
          }}
        />
      )}
    </div>
  )
}
