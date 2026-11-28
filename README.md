# virtualtruck planner

Aplikace pro Euro Truck Simulator 2: z databáze autobusových linek poskládá vlastní linku město po městě a zapíše ji do nového savu jako nabídku linky ve výchozím městě.

- Linka nahradí jednu pravidelnou nabídku (`line_offer_data`, typ `regular`) ve výchozím městě a vydrží v nabídce 3 herní dny.
- Úseky (vzdálenost, čas, trajekt) jsou jen ty, které hra někdy nabídla se zvoleným stupněm náročného jízdního řádu (`tight_schedule_rank`), časy se podle něj liší. Stupně dalších dvou dovedností se do nabídky jen zapíšou.
- Původní save zůstává beze změny, linka se zapíše do nové očíslované složky v `save/`. Ve hře ji vyber v „Načíst hru“, „Pokračovat“ načte autosave.
- Hra musí být při zápisu zavřená a save v textovém formátu (`uset g_save_format "2"` v `config.cfg`).
- Trasu jde skládat po úsecích, nebo zadat odkud a kam (nejrychlejší trasa podle času úseků včetně trajektů). Schematická mapa ukazuje trasu a město, na které najedeš myší.
- Trasy jde uložit a později načíst (`routes.json` v `~/Library/Application Support/virtualtruck-planner/`).
- Databáze linek (`eut2.jsonl`, jeden řádek `{"offer": {…}}` na nabídku ze savu) není součástí repa. Tlačítko „Aktualizovat databázi linek“ do ní přidá nabídky ze všech savů profilu, které v ní ještě nejsou (savy v binárním formátu přeskočí).

## Struktura

- `core/` – jádro v Rustu: dešifrování savu, úseky z databáze, zápis linky.
- `src/` – rozhraní (Vite + React + TS).
- `src-tauri/` – aplikace pro macOS (Tauri 2), volá jádro.
- `dev-server/` – jádro přes HTTP, aby rozhraní šlo při vývoji spustit v prohlížeči.

## Vývoj

Vše běží v Dockeru, na počítači není potřeba Rust ani Node.

```sh
docker compose up
```

Rozhraní je na http://localhost:5190. Do kontejneru se připojí složka ETS2 (výchozí `~/Library/Application Support/Euro Truck Simulator 2`, jinak `ETS2_DIR`) a složka s databází linek (výchozí `../linky`, jinak `LINES_DIR`). **Zápis jde do skutečného profilu**, na zkoušení nastav `ETS2_DIR` na kopii.

Uložené trasy se ve vývoji čtou a zapisují do stejného souboru jako v aplikaci (jinak `ROUTES_DIR`).

Testy a kontrola Tauri části:

```sh
docker compose run --rm server cargo test
docker compose run --rm server cargo check -p virtualtruck-planner
```

## Mapa

`src/map.json` (silnice a města) se generuje z výstupu parseru [TruckSim Maps](https://github.com/truckermudgeon/maps), který je ve virtualtruck-app (`tools/trucksim-maps`). Po aktualizaci hry nebo novém DLC:

```sh
npx parser -i "<instalace ETS2>" -o <složka>   # v tools/trucksim-maps, Node ≥ 24
python3 tools/extract-map.py <složka>
```

## Build

Aplikaci pro macOS staví GitHub Actions (`.github/workflows/build.yml`) po pushi značky `v*`, `.dmg` je pak v Releases. Aplikace není podepsaná: při prvním spuštění ji povol v Nastavení → Soukromí a zabezpečení → „Přesto otevřít“.

Verze je v `src-tauri/tauri.conf.json`.
