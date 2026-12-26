import { isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ReactNode, useEffect, useRef, useState } from 'react'
import { call, Cargo, Load, NewJob, OpenedFreightSave, Place, SaveEntry, Target, WrittenJob } from './api'
import { companyName, KM_PER_MILE, miles, OFFER_DAYS } from './format'
import FreightWriteDialog from './FreightWriteDialog'
import Select from './Select'
import { bodyName, trailerLabels } from './trailers'

// 10 000 km, the most the core writes (MAX_DISTANCE_KM in core/src/freight.rs).
const MAX_MILES = 6213
const pounds = (kg: number) => `${Math.round(kg * 2.20462).toLocaleString('cs')} lb`

const URGENCY = ['Běžná', 'Důležitá', 'Spěšná']

type Tab = 'planner' | 'settings'
type Learned = { added: number; total: number; saves: number; unreadable: number }

function loadDir(): string | null {
  try {
    return localStorage.getItem('atsDir') || null
  } catch {
    return null
  }
}

const placeName = (p: Place) => `${p.city} – ${companyName(p)}`
// A profile can exist both locally and in Steam Cloud under one name.
const profileName = (s: SaveEntry) => (s.path.includes('steam_profiles') ? `${s.profile} (Steam)` : s.profile)
const distanceText = (t: Target) => (t.km === null ? 'vzdálenost neznáme' : `${t.exact ? '' : 'asi '}${miles(t.km)} mil`)

export default function Freight({ hidden, gameSwitch }: { hidden: boolean; gameSwitch: ReactNode }) {
  // null until the default folder is known, an emptied field stays empty.
  const [dir, setDir] = useState(loadDir)
  const [saves, setSaves] = useState<SaveEntry[]>([])
  const [savePath, setSavePath] = useState('')
  const [opened, setOpened] = useState<OpenedFreightSave | null>(null)
  const [source, setSource] = useState('')
  const [cargoes, setCargoes] = useState<Cargo[]>([])
  const [cargo, setCargo] = useState('')
  const [targets, setTargets] = useState<Target[]>([])
  const [target, setTarget] = useState('')
  const [loads, setLoads] = useState<Load[]>([])
  const [trailer, setTrailer] = useState('')
  const [urgency, setUrgency] = useState(0)
  // Miles typed by the player instead of the estimate.
  const [typedMiles, setTypedMiles] = useState<string | null>(null)
  const [tab, setTab] = useState<Tab>('planner')
  const [distancesRevision, setDistancesRevision] = useState(0)
  const [learned, setLearned] = useState<Learned | null>(null)
  const [saveName, setSaveName] = useState('')
  const [writeOpen, setWriteOpen] = useState(false)
  const [written, setWritten] = useState<WrittenJob | null>(null)
  const [error, setError] = useState('')
  // Several commands can run at once, a finished one must not unlock the dialog of a running write.
  const [pending, setPending] = useState(0)
  const busy = pending > 0

  const fail = (e: unknown) => setError(String(e))

  async function run(task: () => Promise<void>, wanted = () => true) {
    setError('')
    setPending((n) => n + 1)
    try {
      await task()
    } catch (e) {
      if (wanted()) fail(e)
    } finally {
      setPending((n) => n - 1)
    }
  }

  useEffect(() => {
    if (!isTauri() || writeOpen) return
    const unlisten = listen('open-settings', () => setTab('settings'))
    return () => {
      unlisten.then((stop) => stop())
    }
  }, [writeOpen])

  useEffect(() => {
    if (dir !== null) return
    call<{ atsDir: string | null }>('default_paths')
      .then((p) => setDir(p.atsDir ?? ''))
      .catch(fail)
  }, [dir])

  useEffect(() => {
    if (dir === null) return
    try {
      localStorage.setItem('atsDir', dir)
    } catch {
      // The folder is a convenience only.
    }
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
  }, [dir])

  // Each choice makes the answers to the earlier ones worthless.
  const choice = useRef(0)
  const ask = <T,>(cmd: string, args: object, use: (answer: T) => void) => {
    const mine = ++choice.current
    const wanted = () => mine === choice.current
    run(async () => {
      const answer = await call<T>(cmd, { save: savePath, ...args })
      if (wanted()) use(answer)
    }, wanted)
  }

  const byName = (list: Cargo[]) => list.sort((a, b) => a.name.localeCompare(b.name, 'cs'))
  const byDistance = (list: Target[]) => list.sort((a, b) => (a.km ?? Infinity) - (b.km ?? Infinity))

  const reset = (from: 'source' | 'cargo' | 'target') => {
    if (from === 'source') {
      setCargoes([])
      setCargo('')
    }
    if (from !== 'target') {
      setTargets([])
      setTarget('')
    }
    setLoads([])
    setTrailer('')
    setTypedMiles(null)
    setSaveName('')
  }

  useEffect(() => {
    setOpened(null)
    setSource('')
    reset('source')
    choice.current++
    if (!savePath) return
    ask<OpenedFreightSave>('freight_open', {}, (save) =>
      setOpened({ ...save, sources: save.sources.sort((a, b) => placeName(a).localeCompare(placeName(b), 'cs')) }),
    )
  }, [savePath])

  const chooseSource = (id: string) => {
    setSource(id)
    reset('source')
    ask<Cargo[]>('freight_cargo', { source: id }, (list) => setCargoes(byName(list)))
  }

  const chooseCargo = (id: string) => {
    setCargo(id)
    reset('cargo')
    ask<Target[]>('freight_targets', { source, cargo: id }, (list) => setTargets(byDistance(list)))
  }

  const chooseTarget = (id: string) => {
    setTarget(id)
    reset('target')
    ask<Load[]>('freight_trailers', { source, target: id, cargo }, (list) => {
      setLoads(list)
      setTrailer(list.length ? '0' : '')
    })
  }

  const learn = () =>
    run(async () => {
      setLearned(null)
      setLearned(await call<Learned>('freight_learn', { save: savePath }))
      setDistancesRevision((r) => r + 1)
    })

  const shown = useRef({ savePath, source, cargo, target })
  shown.current = { savePath, source, cargo, target }

  // New distances can bring cargo and targets within their limit or put them out of it.
  useEffect(() => {
    if (!source) return
    const wanted = () => shown.current.savePath === savePath && shown.current.source === source
    run(async () => {
      const goods = await call<Cargo[]>('freight_cargo', { save: savePath, source })
      const list = cargo ? await call<Target[]>('freight_targets', { save: savePath, source, cargo }) : []
      if (!wanted()) return
      setCargoes(byName(goods))
      // The player may have picked another cargo in the meantime.
      const chosen = shown.current.cargo
      if (chosen && !goods.some((c) => c.id === chosen)) {
        choice.current++
        setCargo('')
        reset('cargo')
        return
      }
      if (!cargo || chosen !== cargo) return
      setTargets(byDistance(list))
      if (shown.current.target && !list.some((t) => t.id === shown.current.target)) {
        setTarget('')
        reset('target')
      }
    }, wanted)
  }, [distancesRevision])

  const save = saves.find((s) => s.path === savePath)
  const from = opened?.sources.find((p) => p.id === source)
  const to = targets.find((p) => p.id === target)
  const load = trailer === '' ? undefined : loads[+trailer]
  const labels = trailerLabels(loads)
  const cargoName = cargoes.find((c) => c.id === cargo)?.name ?? ''
  // The same name can be two cargoes, loose and in a container for example.
  const cargoHint = (c: Cargo) => (cargoes.filter((o) => o.name === c.name).length > 1 ? bodyName(c.bodies[0]) : undefined)

  const typed = typedMiles === null ? null : /^\d{1,4}$/.test(typedMiles) && +typedMiles > 0 && +typedMiles <= MAX_MILES ? Math.round(+typedMiles * KM_PER_MILE) : NaN
  const km = to?.exact ? to.km : (typed ?? to?.km ?? null)
  const job: NewJob | null =
    from && to && load && km !== null && !Number.isNaN(km)
      ? { source, target, cargo, variant: load.variant, definition: load.definition, urgency, km }
      : null
  const defaultName = from && to ? `${from.city} - ${to.city}` : ''

  const write = () =>
    run(async () => {
      setWritten(await call<WrittenJob>('freight_write', { save: savePath, job, name: saveName || defaultName }))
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
        <button className={job ? '' : 'secondary'} disabled={!job || busy} onClick={() => {
            setError('')
            setWriteOpen(true)
          }}>
          Zapsat do savu…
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
                  <label>
                    Odkud
                    <Select
                      value={source}
                      onChange={chooseSource}
                      placeholder="Vyber město a firmu"
                      options={opened.sources.map((p) => ({ value: p.id, label: placeName(p), hint: p.discovered ? p.state : `${p.state}, neobjevená` }))}
                    />
                  </label>
                  {source && (
                    <label>
                      Náklad, který firma odesílá
                      <Select
                        value={cargo}
                        onChange={chooseCargo}
                        placeholder="Vyber náklad"
                        options={cargoes.map((c) => ({ value: c.id, label: c.name, hint: cargoHint(c) }))}
                      />
                    </label>
                  )}
                  {cargo && (
                    <label>
                      Kam, jen firmy, které náklad přijímají
                      <Select
                        value={target}
                        onChange={chooseTarget}
                        placeholder="Vyber město a firmu"
                        options={targets.map((p) => ({ value: p.id, label: placeName(p), hint: `${p.state} · ${distanceText(p)}` }))}
                      />
                    </label>
                  )}
                  {to && loads.length > 0 && (
                    <>
                      <label>
                        Návěs
                        <Select
                          value={trailer}
                          onChange={setTrailer}
                          options={loads.map((l, i) => ({ value: String(i), label: labels[i], hint: pounds(l.mass) }))}
                        />
                      </label>
                      <label>
                        Naléhavost
                        <Select value={String(urgency)} onChange={(v) => setUrgency(+v)} options={URGENCY.map((label, i) => ({ value: String(i), label }))} />
                      </label>
                      {to.exact ? (
                        <p className="muted small">Vzdálenost {distanceText(to)} je z nabídky hry.</p>
                      ) : (
                        <>
                          <label>
                            Vzdálenost v mílích
                            <input
                              inputMode="numeric"
                              value={typedMiles ?? (to.km === null ? '' : miles(to.km))}
                              onChange={(e) => setTypedMiles(e.target.value)}
                            />
                          </label>
                          <p className="muted small">
                            {to.km === null
                              ? 'Tuhle vzdálenost neznáme a z mapy ji nejde spočítat, zadej ji ručně.'
                              : 'Odhad z mapy, můžeš ho upravit. Podle vzdálenosti hra počítá odměnu.'}
                          </p>
                          {km === null || Number.isNaN(km) ? <p className="warn small">Zadej celé číslo od 1 do {MAX_MILES}.</p> : null}
                        </>
                      )}
                    </>
                  )}
                </>
              )}
            </div>
          </aside>

          <section className="map-area">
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
                    {km === null || Number.isNaN(km) ? '?' : `${typed === null && !to.exact ? 'asi ' : ''}${miles(km)} mil`}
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
                    <b>{pounds(load.mass)}</b>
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
                    <b>{OFFER_DAYS} herní dny</b>
                    <span>platnost od času v savu</span>
                  </div>
                </div>
              </div>
            ) : (
              <div className="empty muted">Vyber odkud, co a kam pojedeš. Nabízí se jen to, co ve hře může vzniknout.</div>
            )}
          </section>
        </div>
      )}

      {tab === 'settings' && (
        <div className="page">
          <div className="card">
            <label>
              Složka ATS
              <input value={dir ?? ''} onChange={(e) => setDir(e.target.value)} />
            </label>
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

      {writeOpen && from && to && (
        <FreightWriteDialog
          from={from}
          to={to}
          cargo={cargoName}
          profile={save ? profileName(save) : ''}
          name={saveName || defaultName}
          onName={setSaveName}
          busy={busy}
          error={error}
          written={written}
          onWrite={write}
          onClose={() => {
            // The answer of a running write would otherwise show up over the next job.
            if (busy) return
            setWriteOpen(false)
            setWritten(null)
          }}
        />
      )}
    </div>
  )
}
