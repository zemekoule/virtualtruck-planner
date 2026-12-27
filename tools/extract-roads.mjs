#!/usr/bin/env node
// Writes core/data/ats-roads.json: the road network between ATS companies, for estimating distances.
//
// Usage: extract-roads.mjs <dir with usa-graph.json, usa-nodes.json, usa-cities.json and usa-companies.json>
// The files come from the TruckSim Maps parser and its generator (`graph` command), see README.
import fs from 'node:fs'
import path from 'node:path'

// Metres on the map to metres in the game: 1:20 outside cities, 1:3 inside.
const SCALE = 20
const CITY_SCALE = 3
const CELL = 2000

const read = (name) => JSON.parse(fs.readFileSync(path.join(process.argv[2], `usa-${name}.json`)))
const { graph } = read('graph')
const nodes = new Map(read('nodes').map((n) => [n.uid, n]))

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

// A state is a node and the direction it is driven through.
const edges = new Map()
const state = (uid, direction) => `${uid} ${direction}`
for (const [uid, neighbors] of graph)
  for (const direction of ['forward', 'backward'])
    edges.set(
      state(uid, direction),
      neighbors[direction].map((e) => [
        state(e.nodeUid, e.direction),
        e.distance * (inCity(uid) && inCity(e.nodeUid) ? CITY_SCALE : SCALE),
      ]),
    )

const companies = {}
for (const c of read('companies')) {
  if (c.token.startsWith('x_')) continue
  const states = ['forward', 'backward'].map((d) => state(c.nodeUid, d)).filter((s) => edges.has(s))
  if (states.length) (companies[`${c.token}.${c.cityToken}`] ??= []).push(...states)
}
const kept = new Set(Object.values(companies).flat())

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

const target = path.join(import.meta.dirname, '../core/data/ats-roads.json')
const data = { companies: Object.fromEntries(Object.entries(companies).sort().map(([c, states]) => [c, states.map(id)])), roads }
fs.writeFileSync(target, JSON.stringify(data) + '\n')
console.log(`${target}: ${Object.keys(companies).length} companies, ${roads.length} states, ${roads.reduce((n, r) => n + r.length / 2, 0)} roads`)
