# Nabídky autobusových linek a zájezdů (ETS2)

Pravidla jsou vytažená z definic hry (`def.scs`, `locale.scs`, ETS2 1.61–1.62), ne ze SDK. Dvojice `(a, b)` v definicích jsou nejspíš rozsah, ze kterého hra náhodně vybírá; soubor to nikde neříká.

## Generování (`def/bus_economy_data.sii`, `bus_economy.data`)

- Linka má nejvýš 10 zastávek včetně výchozí. Z každého města vede 4–8 linek a 4–8 zájezdů.
- Další zastávka se losuje z 8 nejbližších vhodných měst (u zájezdu z 12), nejvýš z 50. Úsek se nesmí stočit o víc než 65° oproti předchozímu.
- Linka končí na zastávce, kde se mění strana provozu.
- Nabídka se zahodí, když trajekt zabere víc než 55 % času jízdy (u zájezdu 85 %).
- Zájezd: památka je nejmíň 20 km od předchozí zastávky, od výchozí nejvýš 400 km (místní) nebo 1000 km (globální). Památky mají váhy podle priority 2 / 3 / 4.
- Plánovaný čas jízdy: odhad × `offer_time_factor` 1,0 (u zájezdu 1,3) × faktor země + 15 min na každý úsek. Odtud nejspíš častá rezerva při příjezdu (−20 až −60 min).
- Faktor země: `def/country/<země>/bus_data.sii` (`country_bus_data : .bus.data.<země>`), jediný klíč `offer_time_factor`, od 0,95 (Belgie, Nizozemsko, Lucembursko) po 1,40 (Chorvatsko), Česko 1,10.
- Časy zájezdů počítají s dnem od 6:00, večerem od 18:00 a nocí od 0:00.
- Mod může `bus_economy_data.sii` přepsat; manifest musí mít `compatible_versions` podle verze hry, jinak ho hra označí jako nekompatibilní. Hra pak nové hodnoty používá při obměně nabídek, ale počet slotů ve městě (`lines_offer[]`) nezmění – ten se mění až resetem ekonomiky (viz níže).

## Nabídky v savu

- Každé město má `bus_stop : bus_stop.city.<město>` se seznamem `lines_offer[]` → bloky `line_offer_data`:
  - `type` (`regular` = linka, `tourist` = zájezd), `source`, `saved_targets[]`,
  - `targets_distances[]` (km), `targets_times[]`, `targets_base_times[]`, `targets_ferry_times[]` (min),
  - `departure_time_of_day` (minuty od půlnoci), `bus_name`, `expiration_time` (herní čas),
  - `tight_schedule_rank`, `satisfaction_decrease_rank`, `low_acceleration_rank` (0–3, nejspíš požadované dovednosti, viz [bus-skills.md](bus-skills.md)).
- Obměnu řídí `economy_event` s `unit_link: bus_stop.city.<město>`, `param` = index v `lines_offer`, `time` = kdy se nabídka přegeneruje. Nabídka platí medián ~3 h herního času, nejdéle ~10 h.
- Neobjevená města nabídky nemají. Poměr linek a zájezdů je zhruba 1 : 1.
- Prázdné sloty: `source: null`, `bus_name: ""`, `expiration_time: 0`, i ty mají vlastní `economy_event`. Planner do nich nezapisuje.

## Zájezdy

- Zájezd má vždy 2 cíle: památku (`viewpoints.<id>`) a návrat do výchozího města.
- `tight_schedule_rank` je u zájezdů vždy 0. Vzdálenosti a časy zájezdu (město + památka) jsou vždy stejné, na dovednostech ani odjezdu nezávisí. `targets_times` ≈ 1,32–1,36 × `targets_base_times`.
- Památka v definicích: `tourist_bus_stop_data : bstop_data.viewpoints.<id>` (`wait_time_minutes`, `open_day/evening/night`, `priority`, `global`), název přes `photo_album_item : album.viewpoints.<id>` (`name` = klíč lokalizace, `objects_uid` = cutscéna s polohou).

## Zápis linky do savu (ověřeno ve hře)

- Hra přijme přepsanou nabídku a vyhodnotí ji jako normální zakázku (výdělek, XP, spokojenost).
- Při zápisu se posouvá `expiration_time` i čas `economy_event` nabídky a fronta `economy_event_queue` se přeřadí podle času.
- Hra přijme do nabídky i linku delší, než sama nabízí (až 12 úseků), a úseky z různých nabídek včetně trajektu. Dojetí takové linky zatím neověřené.
- `departure_time_of_day` pozdější než čas savu hra vzala ještě týž den (ověřeno jednou); mezi úseky přidala 15 min pobytu.

## Reset ekonomiky

- `uset g_force_economy_reset "1"` v `profiles/<profil>/config_local.cfg`, v logu „Economy reset - explicit override“. Volbu je pak potřeba vrátit na `"0"`.
- Peníze, XP, garáže a řidiči zůstanou, zakázky se zruší bez penalizace, kamion a autobus jde přesunout do zvoleného města (objeví se v servisu), stejně jako po aktualizaci hry. Herní čas se nezmění.
- Hra bere jen savy v očíslovaných složkách (`save/<číslo>/`).
- Teprve reset určí znovu počet slotů nabídek ve městech (s modem na 8–16 linek: 8–15 linek na město, zájezdy beze změny).
