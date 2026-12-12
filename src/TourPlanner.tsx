import { ReactNode, useEffect, useRef, useState } from 'react'
import { call, OfferedTour, OpenedSave, QueuedItem, Tour } from './api'
import { byName, cityName, countryName, Viewpoint, viewpoints } from './cities'
import { clock, duration, nextDeparture, parseClock, weekday } from './format'
import RouteMap from './RouteMap'
import Select from './Select'
import { levelOptions, Ranks, TOUR_SKILLS } from './skills'

type Props = {
  hidden: boolean
  kindSwitch: ReactNode
  opened: OpenedSave
  savePath: string
  db: string
  dbRevision: number
  defaultDeparture: string
  busy: boolean
  run: (task: () => Promise<void>) => Promise<void>
  onAdd: (item: QueuedItem) => void
  inQueue: (item: QueuedItem) => boolean
}
type Mode = 'offers' | 'custom'

const NO_RANKS: Ranks = { tightSchedule: 0, satisfactionDecrease: 0, lowAcceleration: 0 }
const PERIODS: { key: keyof Viewpoint['open']; label: string }[] = [
  { key: 'day', label: 'den' },
  { key: 'evening', label: 'večer' },
  { key: 'night', label: 'noc' },
]

// The game's tour times count the day from 6:00, the evening from 18:00 and the night from 0:00.
function period(minutes: number): keyof Viewpoint['open'] {
  const hour = Math.floor((minutes % 1440) / 60)
  return hour < 6 ? 'night' : hour < 18 ? 'day' : 'evening'
}

function openText(open: Viewpoint['open']) {
  const parts = PERIODS.filter((p) => open[p.key]).map((p) => p.label)
  return parts.length === 3 ? 'otevřeno stále' : parts.length ? `otevřeno ${parts.join(' a ')}` : 'zavřeno'
}

const PAGE = 7

const skillsText = (r: { satisfactionDecrease: number; lowAcceleration: number }) =>
  TOUR_SKILLS.filter(({ key }) => r[key])
    .map(({ key, label }) => `${label} ${r[key]}`)
    .join(' · ') || 'bez dovedností'

export default function TourPlanner({ hidden, kindSwitch, opened, savePath, db, dbRevision, defaultDeparture, busy, run, onAdd, inQueue }: Props) {
  const [start, setStart] = useState('')
  const [mode, setMode] = useState<Mode>('offers')
  const [tours, setTours] = useState<Tour[]>([])
  const [offered, setOffered] = useState<OfferedTour[]>([])
  // A tour offered in the save keeps its slot: writing replaces that very offer.
  const [chosen, setChosen] = useState<(Tour & { slot?: string }) | null>(null)
  const [ranks, setRanks] = useState<Ranks>(NO_RANKS)
  const [departure, setDeparture] = useState(defaultDeparture)
  const [editSkills, setEditSkills] = useState(false)
  const [preview, setPreview] = useState('')
  const [page, setPage] = useState(0)

  // While hidden (another tab, or the line planner) nothing loads, so typing a path in the settings does not query every keystroke.
  const loadKey = `${start}\n${db}\n${dbRevision}\n${savePath}`
  const loaded = useRef('')
  useEffect(() => {
    if (hidden || loaded.current === loadKey) return
    loaded.current = loadKey
    setTours([])
    setOffered([])
    setChosen(null)
    setPage(0)
    if (!start) return
    run(async () => {
      const [fromDb, inSave] = await Promise.all([
        call<Tour[]>('tours_from', { db, city: start }),
        call<OfferedTour[]>('save_tours', { save: savePath, city: start }),
      ]).catch((e) => {
        if (loaded.current === loadKey) loaded.current = ''
        throw e
      })
      if (loaded.current !== loadKey) return
      setTours(fromDb)
      setOffered(inSave)
    })
  }, [loadKey, hidden])

  const destinations = [...tours].sort((a, b) => byName(a.viewpoint, b.viewpoint))
  const vp = chosen?.viewpoint ?? ''
  const info = viewpoints[vp]
  const [there, back] = chosen?.segments ?? []
  const wait = info?.wait ?? 0
  const departureMinutes = parseClock(departure)
  const arrival = departureMinutes !== null && there ? nextDeparture(opened.gameTime, departureMinutes) + there.time : null
  const at = (minutes: number) => `${weekday(minutes)} ${clock(minutes)}`
  const closed = arrival !== null && info && !info.open[period(arrival)]
  const distance = chosen ? there.distance + back.distance : 0
  const driving = chosen ? there.time + wait + back.time : 0

  // A tour from the database only gives the viewpoint and the segments, the skills and departure stay as set.
  const choose = (tour: (Tour & { slot?: string }) | null) => {
    setChosen(tour)
  }
  // An offer of the game presets its skills and departure, the player then adjusts them.
  const chooseOffer = (o: OfferedTour) => {
    choose(o)
    setRanks({ tightSchedule: 0, satisfactionDecrease: o.satisfactionDecrease, lowAcceleration: o.lowAcceleration })
    setDeparture(clock(o.departure))
  }
  const chooseMode = (m: Mode) => {
    setMode(m)
    choose(null)
  }
  const pages = Math.ceil(offered.length / PAGE)
  const tripText = (o: Tour) =>
    `${o.segments[0].distance + o.segments[1].distance} km · ${duration(o.segments[0].time + (viewpoints[o.viewpoint]?.wait ?? 0) + o.segments[1].time)}`

  const tourItem: QueuedItem | null =
    chosen && departureMinutes !== null
      ? {
          kind: 'tour',
          label: `Zájezd ${cityName(start)} - ${cityName(vp)}`,
          city: start,
          viewpoint: vp,
          slot: chosen.slot,
          departure: departureMinutes,
          departureAt: nextDeparture(opened.gameTime, departureMinutes),
          arrivalAt: nextDeparture(opened.gameTime, departureMinutes) + driving,
          ranks,
        }
      : null

  const cityOption = (c: string) => ({ value: c, label: cityName(c), hint: countryName(c) })

  return (
    <div className="work" hidden={hidden}>
      <aside className="panel">
        <div className="scroll">
          <p className="muted small">
            Herní čas savu: den {Math.floor(opened.gameTime / 1440) + 1}, {clock(opened.gameTime % 1440)}
          </p>
          {kindSwitch}

          <label>
            Odkud
            <Select
              value={start}
              onChange={(c) => {
                setStart(c)
              }}
              placeholder="Vyber město"
              options={[...opened.tourCities].sort(byName).map(cityOption)}
            />
          </label>

          {start && (
            <div className="segmented">
              <button className={mode === 'offers' ? 'on' : ''} onClick={() => chooseMode('offers')}>
                Nabídky hry
              </button>
              <button className={mode === 'custom' ? 'on' : ''} onClick={() => chooseMode('custom')}>
                Vlastní cíl
              </button>
            </div>
          )}

          {start && mode === 'offers' && offered.length === 0 && !busy && (
            <p className="muted small">Hra teď v tomto městě žádný zájezd nenabízí.</p>
          )}
          {start && mode === 'custom' && tours.length === 0 && !busy && <p className="muted small">Z tohoto města v databázi žádný zájezd není.</p>}

          {start && mode === 'offers' && offered.length > 0 && (
            <>
              <h3>Zájezdy, které hra teď ve městě nabízí</h3>
              {offered.slice(page * PAGE, (page + 1) * PAGE).map((o) => (
                <button
                  key={o.slot}
                  className={o.slot === chosen?.slot ? 'option on' : 'option'}
                  onMouseEnter={() => setPreview(o.viewpoint)}
                  onMouseLeave={() => setPreview('')}
                  onClick={() => chooseOffer(o)}
                >
                  <span>
                    {cityName(o.viewpoint)}
                    <br />
                    <span className="muted small">
                      odjezd {clock(o.departure)} · {skillsText(o)}
                    </span>
                  </span>
                  <span className="muted small">{tripText(o)}</span>
                </button>
              ))}
              {pages > 1 && (
                <div className="pager">
                  <button className="secondary" disabled={page === 0} onClick={() => setPage(page - 1)}>
                    Předchozí
                  </button>
                  <span className="muted small">
                    {page + 1} / {pages}
                  </span>
                  <button className="secondary" disabled={page === pages - 1} onClick={() => setPage(page + 1)}>
                    Další
                  </button>
                </div>
              )}
            </>
          )}

          {start && mode === 'custom' && tours.length > 0 && (
            <label>
              Cíl
              <Select
                value={vp}
                onChange={(viewpoint) => choose(tours.find((o) => o.viewpoint === viewpoint) ?? null)}
                placeholder="Vyber památku"
                options={destinations.map((o) => ({
                  value: o.viewpoint,
                  label: cityName(o.viewpoint),
                  hint: tripText(o),
                }))}
              />
            </label>
          )}

          {chosen && (
            <>
              <div className="chips">
                {TOUR_SKILLS.map(({ key, label }) => (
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
                  {TOUR_SKILLS.map(({ key, label }) => (
                    <label key={key}>
                      {label}
                      <Select
                        value={String(ranks[key])}
                        options={levelOptions}
                        onChange={(v) => {
                          setRanks({ ...ranks, [key]: +v })
                        }}
                      />
                    </label>
                  ))}
                  <p className="muted small">Náročné jízdní řády hra u zájezdů nedává.</p>
                </div>
              )}

              <label>
                Odjezd
                <input
                  value={departure}
                  onChange={(e) => {
                    setDeparture(e.target.value)
                  }}
                  placeholder="9:00"
                />
              </label>

              <ul className="stops">
                <li>
                  <span className="dot" />
                  {cityName(start)}
                  <span className="muted small">{departureMinutes !== null ? `odjezd ${clock(departureMinutes)}` : ''}</span>
                </li>
                <li className="leg muted small">
                  {there.distance} km · {duration(there.time)}
                  {there.ferry_time ? ` · trajekt ${duration(there.ferry_time)}` : ''}
                </li>
                <li>
                  <span className="dot viewpoint" />
                  {cityName(vp)}
                  <span className="muted small">{arrival !== null ? `příjezd ${at(arrival)}` : ''}</span>
                </li>
                <li className="leg muted small">
                  {info ? `pobyt ${duration(wait)} · ${openText(info.open)}` : 'pobyt a otevírací dobu neznáme'}
                  {closed && <span className="warn">⚠ příjezd v době, kdy je památka zavřená</span>}
                </li>
                <li className="leg muted small">
                  {back.distance} km · {duration(back.time)}
                  {back.ferry_time ? ` · trajekt ${duration(back.ferry_time)}` : ''}
                </li>
                <li>
                  <span className="dot" />
                  {cityName(start)}
                  <span className="muted small">{arrival !== null ? `příjezd ${at(arrival + wait + back.time)}` : ''}</span>
                </li>
              </ul>
            </>
          )}
        </div>

        {chosen && (
          <footer className="foot">
            <div className="summary">
              <div>
                <b>3</b>
                <span>zastávky</span>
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
              <button disabled={!tourItem || inQueue(tourItem)} onClick={() => tourItem && onAdd(tourItem)}>
                {tourItem && inQueue(tourItem) ? 'V zápisu ✓' : 'Přidat do zápisu'}
              </button>
            </div>
          </footer>
        )}
      </aside>

      <section className="map-area">
        {start ? (
          <RouteMap cities={chosen ? [start, vp, start] : [start]} preview={preview} />
        ) : (
          <div className="empty muted">Vyber výchozí město, mapa ukáže zájezd.</div>
        )}
      </section>

    </div>
  )
}
