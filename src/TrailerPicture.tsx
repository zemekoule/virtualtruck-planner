import { ReactNode } from 'react'
import { Load } from './api'

// Side views, a metre is 7 points and the front is on the right. A trailer starts at LEFT, its front end is `r`.
const LEFT = 4
const FULL = 116
const MIDDLE = 100
const SHORT = 60
const GAP = 8

const range = (from: number, to: number, step: number) => Array.from({ length: Math.floor((to - from) / step) + 1 }, (_, i) => from + i * step)
const posts = (from: number, to: number, step: number, top: number, bottom: number) => (
  <path className="line" d={range(from, to, step).map((x) => `M${x} ${top}V${bottom}`).join('')} />
)
/** `count` places evenly between the ends of a trailer. */
const spread = (r: number, count: number) => range(1, count, 1).map((i) => LEFT + ((r - LEFT) * i) / (count + 1))

/** Walls of a tank or a hopper narrowing down to its outlets. */
const cones = (r: number, side: number, ridge: number, bottom: number, outlets: number[], width: number) =>
  outlets.map((x, i) => `${i ? `L${(outlets[i - 1] + width + x) / 2} ${ridge}` : ''}L${x} ${bottom}h${width}`).join('') + `L${r} ${side}`

type Shape = {
  body: (r: number) => ReactNode
  frame?: (r: number) => string
  legsTop?: number
  wheels?: (count: number) => number[]
  wheelSize?: number
}

const plainFrame = (r: number) => (r === SHORT ? `M4 28H${r}v1.8H4z` : `M4 28H${r}v1.8H${r - 24}l-3 1.4H34l-3-1.4H4z`)
const splitFrame = (r: number) => `M4 26h10v2h12v2H4zM${r - 18} 26H${r}v2H${r - 18}z`
const bellyFrame = (r: number) => `M4 28h26v2H4zM${r - 22} 26H${r}v2H${r - 22}z`
const rearWheels = (count: number) => (count < 3 ? [15, 24.5].slice(0, count) : range(0, count - 1, 1).map((i) => 8.5 + i * 9))

const SHAPES: Record<string, Shape> = {
  dryvan: {
    body: (r) => (
      <>
        <rect x="4" y="6" width={r - LEFT} height="22" rx=".8" />
        {posts(11, r - 7, 7, 8, 26)}
        <path className="line" d={`M4 8H${r}M4 26H${r}`} />
      </>
    ),
  },
  insulated: {
    body: (r) => (
      <>
        <rect x="4" y="6" width={r - LEFT} height="22" rx="1.5" />
        <path className="line" d={`M4 10H${r}M4 24H${r}M8 10v14M${r - 4} 10v14`} />
      </>
    ),
  },
  refrigerated: {
    body: (r) => (
      <>
        <rect x="4" y="6" width={r - 6} height="22" rx="1.5" />
        <path className="line" d={`M4 24.5H${r - 2}M8 6v18.5`} />
        <path className="frame" d={`M${r - 1.4} 7.5h3.4q2 0 2 2v9q0 1.5-1.5 1.5h-3.9z`} />
        <path className="line" d={`M${r - 0.4} 11h3.4m-3.4 2h3.4m-3.4 2h3.4`} />
        {r > SHORT && <rect className="frame" x={r - 50} y="29.6" width="10" height="4.4" rx="1" />}
      </>
    ),
  },
  curtainside: {
    body: (r) => (
      <>
        <path d={`M4 6H${r}v22H4z`} />
        <path className="line" d={`M4 8.4H${r}M4 25.6H${r}M8 8.4v17.2M${r - 4} 8.4v17.2`} />
        <path className="line" d={range(14, r - 8, 11.5).map((x) => `M${x} 8.4q1.6 8.6 0 17.2`).join('')} />
        <path className="strap" d={range(14, r - 8, 11.5).map((x) => `M${x} 23v4.6`).join('')} />
      </>
    ),
  },
  container: {
    frame: (r) => `M4 28.8H${r}v1.6H4z`,
    body: () => (
      <>
        <rect x="5" y="7" width="110" height="20.6" />
        {posts(9.5, 110.5, 3.2, 9.4, 25.2)}
        <path className="line" d="M5 9.4h110M5 25.2h110" />
        <path className="frame" d="M5 7h3v2H5zM112 7h3v2h-3zM5 25.6h3v3.2H5zM112 25.6h3v3.2h-3z" />
      </>
    ),
  },
  flatbed: {
    body: (r) => (
      <>
        <rect x="4" y="25" width={r - LEFT} height="3" />
        {posts(9, r - 5, 6, 25.8, 28)}
        <path d={`M${r - 2} 17h2v8h-2z`} />
      </>
    ),
  },
  dropdeck: {
    frame: () => 'M4 30h78l5-6h29v1.8H89l-5 6H4z',
    legsTop: 26,
    wheels: (count) => (count < 3 ? [13, 27] : range(0, count - 1, 1).map((i) => 9 + i * 9)),
    wheelSize: 3.7,
    body: () => <path d="M4 27.6h76.6l5-5.8H116v2.6H87l-5 5.8H4z" />,
  },
  lowboy: {
    frame: () => '',
    legsTop: 0,
    wheels: (count) => [[12, 22], [9, 17.6, 26.2], [6, 13.5, 21, 28.5]][Math.min(Math.max(count, 2), 4) - 2],
    wheelSize: 3.7,
    body: () => (
      <>
        <path d="M4 26h27l5 5h50l6-10.5q1-1.5 3-1.5h21v3.4H97L90.4 34H34.6l-4.8-5H4z" />
        <path className="line" d="M40 32.6h45" />
      </>
    ),
  },
  log: {
    body: () => (
      <>
        <path d="M5 26h110v2H5z" />
        <path d={range(8, 108, 20).map((x) => `M${x} 8h1.8v18H${x}z`).join('')} />
        <path className="frame" d={range(5.6, 105.6, 20).map((x) => `M${x} 24h6.6v2H${x}z`).join('')} />
        <path d="M113.4 6h1.8v20h-1.8z" />
      </>
    ),
  },
  dumper: {
    body: (r) => (
      <>
        <path d={`M3 9H${r - 1}l-1.6 18H9z`} />
        <path className="line" d={range(14, r - 8, 8.5).map((x) => `M${x} 11V26`).join('') + `M3.6 11H${r - 1.4}`} />
        <path className="frame" d={`M${r - 0.2} 8h2v20h-2zM2 8H${r}v1.6H2z`} />
      </>
    ),
  },
  hopper: {
    frame: splitFrame,
    legsTop: 27,
    body: (r) => {
      const outlets = r === SHORT ? [27] : [33, r - 32]
      return (
        <>
          <path d={`M4 9Q${(LEFT + r) / 2} 4 ${r} 9V18H4z`} />
          <path d={`M4 18${cones(r, 18, 21, 31.5, outlets, 9)}z`} />
          <path className="line" d={`M4 10.6Q${(LEFT + r) / 2} 6.6 ${r} 10.6M4 18H${r}`} />
          <path className="frame" d={outlets.map((x) => `M${x - 1} 31.5h11v2h-11z`).join('')} />
        </>
      )
    },
  },
  silo: {
    frame: (r) => `M4 25h12v3h10v2H4zM${r - 12} 25H${r}v2H${r - 12}z`,
    legsTop: 26,
    body: (r) => {
      const outlets = r === SHORT ? [23, 38] : [33, (r + 13) / 2, r - 20]
      return (
        <>
          <path d={`M10 7H${r - 6}q6 0 6 6v5H4v-5q0-6 6-6z`} />
          <path d={`M4 18${cones(r, 18, 20.5, 31, outlets, 5)}z`} />
          <path className="line" d={`M4 17H${r}` + spread(r, outlets.length - 1).map((x) => `M${x} 7v11`).join('')} />
          <path className="frame" d={spread(r, outlets.length).map((x) => `M${x - 3.5} 5h7v2h-7z`).join('') + `M${outlets[0]} 32.4H${outlets[outlets.length - 1] + 5}v1.4H${outlets[0]}z`} />
        </>
      )
    },
  },
  bulkfeed: {
    body: () => (
      <>
        <path d="M8 11h106v9l-6 8H14l-6-8z" />
        <path className="line" d="M8 20h106M25.7 11v17M43.3 11v17M61 11v17M78.7 11v17M96.3 11v17" />
        <path className="frame" d="M4 8.2 104 5.4l.1 2.4L8 10.6V28H5.6V10.7H4z" />
      </>
    ),
  },
  fueltank: {
    body: () => (
      <>
        <path d="M8 9h98q9 0 9 9t-9 9H8q-4 0-4-4V13q0-4 4-4z" />
        <path className="line" d="M31 9v18M55 9v18M79 9v18M4 22h110" />
        <path className="frame" d="M15 6.8h6V9h-6zM40 6.8h6V9h-6zM64 6.8h6V9h-6zM89 6.8h6V9h-6zM10 5.4h92v1H10zM46 31h22v3H46z" />
      </>
    ),
  },
  foodtank: {
    body: () => (
      <>
        <rect x="4" y="8.5" width="112" height="18.5" rx="5" />
        <path className="line" d="M10 13.5h100M9 8.5V27M111 8.5V27" />
        <path className="frame" d="M55 6h10v2.5H55zM1.6 9h1.2v24H1.6zM1.6 12h3v1h-3zM1.6 17h3v1h-3zM1.6 22h3v1h-3z" />
      </>
    ),
  },
  chemtank: {
    body: () => (
      <>
        <rect x="6" y="12" width="109" height="14.5" rx="5" />
        <path className="ring" d={range(15, 107, 11.5).map((x) => `M${x} 11.2v16`).join('')} />
        <path className="frame" d="M52 7h18v1H52zM52 7h1v5h-1zM69 7h1v5h-1zM57 9.5h8V12h-8z" />
      </>
    ),
  },
  gastank: {
    body: () => (
      <>
        <rect x="3" y="7" width="114" height="20.5" rx="10.2" />
        <path className="line" d="M13 7v20.5M107 7v20.5M39 7v20.5M81 7v20.5" />
        <path className="frame" d="M1.5 24h6v5h-6z" />
      </>
    ),
  },
  livestock: {
    frame: bellyFrame,
    legsTop: 27,
    body: () => (
      <>
        <path d="M4 6h112v20H95l-4 6H36l-4-4H4z" />
        <path className="slots" d="M8 10.5h104M8 14.5h104M8 20h104M8 24h84" />
        <path className="line" d="M4 17.3h112M36 6v25M64 6v25M91 6v25" />
      </>
    ),
  },
  chipvan: {
    frame: bellyFrame,
    legsTop: 27,
    body: () => (
      <>
        <path d="M4 7h112v19H95l-4 6H36l-4-4H4z" />
        {posts(9, 111, 5, 9, 25)}
        <path className="line" d="M4 9h112" />
        <path className="frame" d="M4 5h112v2H4z" />
      </>
    ),
  },
}

SHAPES.lowbed = SHAPES.dropdeck
SHAPES.flatbed_brck = SHAPES.flatbed

// Trailers made for a single cargo have bodies of their own.
const OTHER: Shape = {
  body: () => (
    <>
      <path d="M4 25h112v3H4z" />
      <path className="unknown" d="M9 8h102v16.5H9z" />
    </>
  ),
}

const Wheels = ({ at, size = 4 }: { at: number[]; size?: number }) => (
  <>
    {at.map((x) => (
      <g key={x}>
        <circle className="wheel" cx={x} cy={38 - size} r={size} />
        <circle className="hub" cx={x} cy={38 - size} r={size * 0.4} />
      </g>
    ))}
  </>
)

function Trailer({ shape, r, axles, legs, centred }: { shape: Shape; r: number; axles: number; legs: boolean; centred?: boolean }) {
  const { body, frame = plainFrame, legsTop = 29, wheels = rearWheels, wheelSize } = shape
  return (
    <>
      <path className="frame" d={frame(r)} />
      {legs && legsTop > 0 && <path className="frame" d={`M${r - (r === SHORT ? 20 : 28)} ${legsTop}h2.4V36.5h1.4V38h-5.2v-1.5h1.4z`} />}
      <Wheels at={centred ? range(0, axles - 1, 1).map((i) => (LEFT + r) / 2 + (i - (axles - 1) / 2) * 9) : wheels(axles)} size={wheelSize} />
      {body(r)}
    </>
  )
}

/** A lowboy is always one trailer, longer sets add axles in front of it and behind it. */
function LowboySet({ chain, axles }: { chain: string; axles: number }) {
  const added = chain === 'triple' ? axles / 3 : 2
  const places = range(0, added - 1, 1)
  return (
    <>
      <path className="frame" d="M98 24.2h30l4-4.6h14v3.2h-12.6l-4 4.6H98z" />
      <Wheels at={places.map((i) => 103 + i * 8.6)} size={3.7} />
      <Trailer shape={SHAPES.lowboy} r={FULL} axles={chain === 'triple' ? added : axles - added} legs={false} />
      {chain === 'triple' && (
        <>
          <path className="frame" d="M-31 26.4H4v2.8h-35z" />
          <Wheels at={places.map((i) => -8 - i * 8.6)} size={3.7} />
        </>
      )}
    </>
  )
}

type Placed = { r: number; axles: number; centred?: boolean }

/** European sets have no dolly: the second trailer hangs on the first one, or has its axles in the middle. */
const isEuropean = ({ chain, axles }: Load) => chain === 'b_double' || (chain === 'double' && axles > 3)

/** Front ends and axles of the trailers of a set from the first one, between American ones is always a dolly with one axle. */
function trailersOf(load: Load): Placed[] {
  const { chain, axles } = load
  if (isEuropean(load)) {
    return chain === 'b_double'
      ? [{ r: SHORT, axles: axles / 2 }, { r: FULL, axles: axles / 2 }]
      : [{ r: FULL, axles: 3 }, { r: SHORT, axles: axles - 3, centred: true }]
  }
  const short = { r: SHORT, axles: 1 }
  if (chain === 'double') return [short, short]
  if (chain === 'triple') return [short, short, short]
  if (chain === 'rmdouble') return [{ r: MIDDLE, axles: axles - 2 }, short]
  return [{ r: axles === 1 && chain ? SHORT : FULL, axles }]
}

/** Side view of a trailer; its name is always written next to it. */
export default function TrailerPicture({ load }: { load: Load }) {
  const { body, chain, axles } = load
  if (body === 'lowboy' && (chain === 'double' || chain === 'triple')) {
    const left = chain === 'triple' ? -33 : 0
    return (
      <svg className="trailer" viewBox={`${left} 0 ${150 - left} 40`} aria-hidden="true">
        <LowboySet chain={chain} axles={axles} />
      </svg>
    )
  }
  const shape = SHAPES[body] ?? OTHER
  let x = 0
  const placed = trailersOf(load)
    .reverse()
    .map((t) => {
      const at = x
      x += t.r - LEFT + GAP
      return { ...t, at }
    })
  const width = x - GAP + LEFT + 6
  // A short trailer keeps the scale of a long one.
  const shown = Math.max(width, FULL + 6)
  return (
    <svg className="trailer" viewBox={`${(width - shown) / 2} 0 ${shown} 40`} aria-hidden="true">
      {placed.map((t, i) => {
        const first = i === placed.length - 1
        return (
          <g key={t.at} transform={`translate(${t.at})`}>
            {!first && (
              <>
                <path className="frame" d={`M${t.r - 14} 29.8h9v1.4h${GAP + 8}v1.4H${t.r - 14}z`} />
                {!isEuropean(load) && <Wheels at={[t.r - 10]} />}
              </>
            )}
            <Trailer shape={shape} r={t.r} axles={t.axles} legs={first} centred={t.centred} />
          </g>
        )
      })}
    </svg>
  )
}
