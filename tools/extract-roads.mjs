#!/usr/bin/env node
// Writes core/data/<game>-roads.json: the road network between the companies, for estimating distances.
//
// Usage: extract-roads.mjs <ats|eut2> <dir with the graph, nodes, cities, companies, countries and ferries of the map>
// The files come from the TruckSim Maps parser and its generator (`graph` command), see README.
import fs from 'node:fs'
import path from 'node:path'

// Metres on the map to metres in the game; the ETS2 scales fit the distances in the game's offers.
const GAMES = { ats: { map: 'usa', scale: 20 }, eut2: { map: 'europe', scale: 19, countryScales: { uk: 15 } } }
const CITY_SCALE = 3
const CELL = 2000

const [game, dir] = process.argv.slice(2)
const { map, scale, countryScales = {} } = GAMES[game]
const read = (name) => JSON.parse(fs.readFileSync(path.join(dir, `${map}-${name}.json`)))
const { graph } = read('graph')
const nodes = new Map(read('nodes').map((n) => [n.uid, n]))
const scales = new Map(read('countries').map((c) => [c.id, countryScales[c.token] ?? scale]))

const cells = new Map()
for (const area of read('cities').flatMap((c) => c.areas)) {
  const [w, h] = [area.width / 2, area.height / 2]
  for (let x = Math.floor((area.x - w) / CELL); x <= Math.floor((area.x + w) / CELL); x++)
    for (let y = Math.floor((area.y - h) / CELL); y <= Math.floor((area.y + h) / CELL); y++) {
      const key = `${x},${y}`
      if (!cells.has(key)) cells.set(key, [])
      cells.get(key).push(area)
    }
}
const inCity = (uid) => {
  const n = nodes.get(uid)
  const areas = n && cells.get(`${Math.floor(n.x / CELL)},${Math.floor(n.y / CELL)}`)
  return !!areas?.some((a) => Math.abs(n.x - a.x) <= a.width / 2 && Math.abs(n.y - a.y) <= a.height / 2)
}
const scaleOf = (from, to) => (inCity(from) && inCity(to) ? CITY_SCALE : (scales.get(nodes.get(from)?.forwardCountryId) ?? scale))

// A state is a node and the direction it is driven through.
const edges = new Map()
const state = (uid, direction) => `${uid} ${direction}`
const connections = new Map(read('ferries').map((f) => [f.nodeUid, f.connections]))
const ferries = []
for (const [uid, neighbors] of graph)
  for (const direction of ['forward', 'backward']) {
    const from = state(uid, direction)
    edges.set(from, [])
    for (const e of neighbors[direction]) {
      const to = state(e.nodeUid, e.direction)
      if (e.isFerry) {
        const { time, price } = connections.get(uid).find((c) => c.nodeUid === e.nodeUid)
        ferries.push([from, to, time, price])
      } else edges.get(from).push([to, e.distance * scaleOf(uid, e.nodeUid)])
    }
  }

const companies = {}
for (const c of read('companies')) {
  if (c.token.startsWith('x_')) continue
  const states = ['forward', 'backward'].map((d) => state(c.nodeUid, d)).filter((s) => edges.has(s))
  if (states.length) (companies[`${c.token}.${c.cityToken}`] ??= []).push(...states)
}
const kept = new Set([...Object.values(companies).flat(), ...ferries.flatMap(([from, to]) => [from, to])])

// A state with a single way on is skipped, its length goes to the edge leading into it.
const follow = ([to, length]) => {
  for (const seen = new Set(); !kept.has(to) && !seen.has(to); ) {
    seen.add(to)
    const next = edges.get(to) ?? []
    if (next.length === 0) return null
    if (next.length > 1) break
    length += next[0][1]
    to = next[0][0]
  }
  return [to, length]
}
const ids = new Map()
const id = (s) => ids.get(s) ?? (ids.set(s, ids.size), ids.size - 1)
kept.forEach(id)
const roads = []
for (const [s, i] of ids) {
  const shortest = new Map()
  for (const edge of (edges.get(s) ?? []).map(follow)) {
    if (edge && edge[0] !== s) shortest.set(edge[0], Math.min(edge[1], shortest.get(edge[0]) ?? Infinity))
  }
  roads[i] = [...shortest].flatMap(([to, length]) => [id(to), Math.round(length)])
}

const target = path.join(import.meta.dirname, `../core/data/${game}-roads.json`)
const data = {
  companies: Object.fromEntries(Object.entries(companies).sort().map(([c, states]) => [c, states.map(id)])),
  roads,
  ferries: ferries.map(([from, to, time, price]) => [id(from), id(to), time, price]),
}
fs.writeFileSync(target, JSON.stringify(data) + '\n')
console.log(`${target}: ${Object.keys(companies).length} companies, ${roads.length} states, ${roads.reduce((n, r) => n + r.length / 2, 0)} roads, ${ferries.length} ferries`)
