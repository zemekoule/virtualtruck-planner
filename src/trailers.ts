import { Load } from './api'
import { Game } from './units'

const BODIES: Record<string, string> = {
  bulkfeed: 'Krmivová cisterna', chemtank: 'Chemická cisterna', chipvan: 'Návěs na štěpku', container: 'Kontejner', curtainside: 'Plachtový návěs',
  dropdeck: 'Snížený valník', dryvan: 'Skříňový návěs', dumper: 'Sklápěč', flatbed: 'Valník', flatbed_brck: 'Valník na palety', foodtank: 'Potravinářská cisterna',
  fueltank: 'Palivová cisterna', gastank: 'Plynová cisterna', hopper: 'Výsypný návěs', insulated: 'Izolovaný návěs', livestock: 'Návěs na zvířata',
  log: 'Klanicový návěs', lowbed: 'Nízký podvalník', lowboy: 'Podvalník', refrigerated: 'Chladírenský návěs', silo: 'Silo',
}

export const bodyName = (body: string) => BODIES[body] ?? 'Návěs pro tento náklad'

const CHAINS: Record<string, string> = { b_double: 'B-double', double: 'dvojitý', rmdouble: 'dvojitý Rocky Mountain', triple: 'trojitý' }

// ETS2 trailers carry the maker in the definition, ATS ones in the variant.
const MAKERS: Record<string, string> = {
  feldbinder: 'Feldbinder', kassbohrer: 'Kässbohrer', kogel: 'Kögel', krone: 'Krone', schmitz: 'Schmitz Cargobull', schwmuller: 'Schwarzmüller', tirsan: 'Tırsan', wielton: 'Wielton',
}
const maker = ({ variant, definition }: Load) =>
  variant.startsWith('lk_') ? 'Lode King' : /^pre?_/.test(variant) ? 'Prestige' : (MAKERS[definition.split('.')[0]] ?? '')

const axles = (count: number) => `${count} ${count === 1 ? 'náprava' : count < 5 ? 'nápravy' : 'náprav'}`

/** Labels of the trailers offered together; those that would read the same are numbered. */
export function trailerLabels(loads: Load[], game: Game): string[] {
  const labels = loads.map((l) => {
    const feet = game === 'ats' && l.definition.match(/_(\d\d)/)?.[1]
    return [
      bodyName(l.body),
      l.chain && CHAINS[l.chain],
      l.chain === 'single' && feet && `${feet} stop`,
      axles(l.axles),
      maker(l),
    ]
      .filter(Boolean)
      .join(', ')
  })
  return labels.map((label, i) => {
    if (labels.indexOf(label) === labels.lastIndexOf(label)) return label
    return `${label} (${labels.slice(0, i + 1).filter((l) => l === label).length})`
  })
}
