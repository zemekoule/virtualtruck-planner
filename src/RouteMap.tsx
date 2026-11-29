import { useEffect, useRef, useState } from 'react'
import { cityName, viewpoints } from './cities'

type MapData = { roads: number[]; cities: Record<string, [number, number]> }

// Smallest shown area in map units (10 game units), so a single city still has its surroundings around it.
const MIN_SPAN = 2500

export default function RouteMap({ cities, preview }: { cities: string[]; preview: string }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [data, setData] = useState<MapData | null>(null)
  const [[width, height], setSize] = useState([0, 0])

  useEffect(() => {
    import('./map.json').then((m) => setData(m.default as unknown as MapData))
  }, [])

  useEffect(() => {
    const el = canvas.current
    if (!el) return
    const observer = new ResizeObserver(() => setSize([el.clientWidth, el.clientHeight]))
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  useEffect(() => {
    const el = canvas.current
    if (!el || !data || !width || !height) return
    const ctx = el.getContext('2d')!
    const dpr = window.devicePixelRatio || 1
    el.width = width * dpr
    el.height = height * dpr
    ctx.scale(dpr, dpr)
    const css = getComputedStyle(document.documentElement)
    const color = (name: string) => css.getPropertyValue(name).trim()

    const at = (code: string): [number, number] | undefined =>
      data.cities[code] ?? (viewpoints[code] ? [viewpoints[code].x, viewpoints[code].y] : undefined)
    const focus = [...cities, preview].flatMap((c) => (c && at(c) ? [at(c)!] : []))
    const points = focus.length ? focus : Object.values(data.cities)
    let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity]
    for (const [x, y] of points) {
      minX = Math.min(minX, x)
      minY = Math.min(minY, y)
      maxX = Math.max(maxX, x)
      maxY = Math.max(maxY, y)
    }
    const scale = Math.min(width / Math.max(maxX - minX, MIN_SPAN), height / Math.max(maxY - minY, MIN_SPAN)) / 1.25
    const cx = (minX + maxX) / 2
    const cy = (minY + maxY) / 2
    const px = (x: number) => width / 2 + (x - cx) * scale
    const py = (y: number) => height / 2 + (y - cy) * scale
    const visible = (x: number, y: number) => px(x) > -50 && px(x) < width + 50 && py(y) > -50 && py(y) < height + 50

    ctx.fillStyle = color('--bg')
    ctx.fillRect(0, 0, width, height)

    ctx.strokeStyle = color('--muted')
    ctx.globalAlpha = 0.45
    ctx.lineWidth = 0.7
    ctx.beginPath()
    const r = data.roads
    for (let i = 0; i < r.length; i += 4) {
      if (!visible(r[i], r[i + 1]) && !visible(r[i + 2], r[i + 3])) continue
      ctx.moveTo(px(r[i]), py(r[i + 1]))
      ctx.lineTo(px(r[i + 2]), py(r[i + 3]))
    }
    ctx.stroke()
    ctx.globalAlpha = 1

    ctx.font = '11px system-ui, sans-serif'
    ctx.fillStyle = color('--muted')
    for (const [code, [x, y]] of Object.entries(data.cities)) {
      if (!visible(x, y) || cities.includes(code) || code === preview) continue
      ctx.fillRect(px(x) - 1.5, py(y) - 1.5, 3, 3)
      if (scale > 0.08) ctx.fillText(cityName(code), px(x) + 4, py(y) - 4)
    }

    const route = cities.filter(at)
    ctx.strokeStyle = color('--accent')
    ctx.lineWidth = 2.5
    ctx.beginPath()
    route.forEach((c, i) => (i ? ctx.lineTo : ctx.moveTo).call(ctx, px(at(c)![0]), py(at(c)![1])))
    ctx.stroke()

    if (preview && at(preview) && route.length) {
      const [lx, ly] = at(route[route.length - 1])!
      ctx.setLineDash([6, 5])
      ctx.lineWidth = 2
      ctx.strokeStyle = color('--text')
      ctx.beginPath()
      ctx.moveTo(px(lx), py(ly))
      ctx.lineTo(px(at(preview)![0]), py(at(preview)![1]))
      ctx.stroke()
      ctx.setLineDash([])
    }

    ctx.font = 'bold 12px system-ui, sans-serif'
    const marker = (code: string, fill: string) => {
      const [x, y] = at(code)!
      ctx.fillStyle = fill
      ctx.beginPath()
      if (viewpoints[code]) {
        // Viewpoints are diamonds, cities dots.
        ctx.moveTo(px(x), py(y) - 7)
        ctx.lineTo(px(x) + 6, py(y))
        ctx.lineTo(px(x), py(y) + 7)
        ctx.lineTo(px(x) - 6, py(y))
        ctx.closePath()
      } else {
        ctx.arc(px(x), py(y), 5, 0, Math.PI * 2)
      }
      ctx.fill()
      ctx.fillStyle = color('--text')
      ctx.fillText(cityName(code), px(x) + 8, py(y) - 6)
    }
    route.forEach((c) => marker(c, color('--accent')))
    if (preview && at(preview)) marker(preview, color('--text'))
  }, [data, width, height, cities, preview])

  return <canvas ref={canvas} className="map" />
}
