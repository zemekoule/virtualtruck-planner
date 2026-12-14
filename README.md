# virtualtruck planner

Aplikace pro Euro Truck Simulator 2: z databáze autobusových linek poskládá vlastní linku město po městě nebo zájezd k památce a zapíše je do nového savu jako nabídku ve výchozím městě.

- Linka nahradí jednu pravidelnou nabídku (`line_offer_data`, typ `regular`) ve výchozím městě a vydrží v nabídce 3 herní dny.
- Úseky (vzdálenost, čas, trajekt) jsou jen ty, které hra někdy nabídla se zvoleným stupněm náročného jízdního řádu (`tight_schedule_rank`), časy se podle něj liší. Stupně dalších dvou dovedností se do nabídky jen zapíšou.
- Původní save zůstává beze změny, linka se zapíše do nové očíslované složky v `save/`. Ve hře ji vyber v „Načíst hru“, „Pokračovat“ načte autosave.
- Hra musí být při zápisu zavřená. Planner čte textové i binární savy (`g_save_format` v `config.cfg` může být `"0"` i `"2"`), linku zapisuje vždy textově a hra ji načte při obou nastaveních.
- Trasu jde vybrat z linek, které hra ve městě nabízí ve vybraném savu („Nabídky hry“: výběr předvyplní trasu, dovednosti a odjezd a linka se zapíše místo té nabídky), skládat po úsecích, nebo zadat odkud a kam (nejrychlejší trasa podle času úseků včetně trajektů). Úseky vybrané nabídky platí i bez databáze, jiný stupeň náročného jízdního řádu ale bere časy z databáze. Schematická mapa ukazuje trasu a město, na které najedeš myší.
- Zájezd (město → památka → zpět) nahradí jednu nabídku zájezdu (typ `tourist`) ve výchozím městě. „Nabídky hry“ jsou zájezdy, které hra ve městě nabízí ve vybraném savu, s odjezdem a dovednostmi; výběr je předvyplní a zájezd se zapíše místo té nabídky. „Vlastní cíl“ nabídne památky, ke kterým hra z města někdy zájezd nabídla (databáze linek). Časy zájezdu na dovednostech nezávisí, náročný jízdní řád hra u zájezdů nedává. Plánovač ukáže příjezd na památku, pobyt a otevírací dobu z definic hry a upozorní na příjezd v době, kdy je zavřená.
- Nabídky bez autobusu (prázdné sloty, `bus_name: ""`) se nepřepisují.
- U linky jde zvolit i den odjezdu (dnes až za 3 dny), aby šly naplánovat navazující linky. Den slouží jen plánovači (příjezd, upozornění na vypršení nabídky), save drží jen čas odjezdu.
- Do jednoho savu jde zapsat víc linek a zájezdů najednou: „Přidat do zápisu“ je dá do fronty („K zápisu“ v hlavičce), každá nahradí jinou nabídku. Trasa bez vybrané nabídky hry vezme ve výchozím městě první nabídku, kterou nepřepisuje jiná trasa zápisu. Fronta platí jen pro vybraný save, při změně savu se vyprázdní.
- Trasy jde uložit a později načíst (`routes.json` v `~/Library/Application Support/virtualtruck-planner/`) Uložená trasa se načítá z databáze linek, proto uložení trasy z nabídky hry databázi nejdřív aktualizuje.
- Databáze linek (`eut2.jsonl`, jeden řádek `{"offer": {…}}` na nabídku ze savu, bez autobusu a času odjezdu – ty plánovač bere jen z nabídek ve vybraném savu) není součástí repa. Tlačítko „Aktualizovat databázi linek“ do ní přidá nabídky ze všech savů profilu, které v ní ještě nejsou (savy, které nejde přečíst, přeskočí).

Co víme o savu, nabídkách linek a herním čase, je v [`docs/`](docs/).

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

Rozhraní je na http://localhost:5190. Do kontejneru se připojí složka ETS2 (výchozí `~/Library/Application Support/Euro Truck Simulator 2`, jinak `ETS2_DIR`) a složka s databází linek (výchozí `../linky`, jinak `LINES_DIR`). **Zápis jde do skutečného profilu**, na zkoušení nastav `ETS2_DIR` na kopii. Pozor na `docker compose run web …`: přes `depends_on` znovu vytvoří `server` s výchozí složkou ETS2, tedy se skutečným profilem – pouštěj s `--no-deps` a před zápisem ověř mount (`docker inspect`).

Rozhraní je dostupné jen z tohoto počítače: port 5190 je publikovaný na `127.0.0.1` a dev-server (8787) zůstává v síti Compose. Dev-server přijme jen `POST /api/<příkaz>` s `Content-Type: application/json`, objektem JSON v těle a `Origin` `http://localhost:5190` nebo `http://127.0.0.1:5190`; jinak vrátí chybu a příkaz nespustí. Kontrola původu chrání před cizími stránkami v prohlížeči, ne před programy na tomto počítači – ty se k rozhraní dostanou dál.

Uložené trasy se ve vývoji čtou a zapisují do stejného souboru jako v aplikaci (jinak `ROUTES_DIR`).

Testy a kontrola Tauri části:

```sh
docker compose run --rm server cargo test
docker compose run --rm server cargo check -p virtualtruck-planner
```

## Mapa

Mapa je schematická (jen silnice a města), ne plná mapa z virtualtruck-app: plná je pro desktopovou aplikaci příliš velká a její kód je pod GPL.

`src/map.json` (silnice a města) se generuje z výstupu parseru [TruckSim Maps](https://github.com/truckermudgeon/maps), který je ve virtualtruck-app (`tools/trucksim-maps`). Po aktualizaci hry nebo novém DLC:

```sh
npx parser -i "<instalace ETS2>" -o <složka>   # v tools/trucksim-maps, Node ≥ 24
python3 tools/extract-map.py <složka>
python3 tools/extract-viewpoints.py <složka> "<instalace ETS2>"
```

`src/viewpoints.json` (památky zájezdů: český název, poloha, pobyt a otevírací doba) bere názvy a otevírací dobu z archivů hry a polohu z `europe-cutscenes.json`.

## Build

Aplikaci pro macOS staví GitHub Actions (`.github/workflows/build.yml`) po pushi značky `v*`, `.dmg` je pak v Releases. Aplikace má jen ad-hoc podpis (bez účtu u Applu): při prvním spuštění ji povol v Nastavení → Soukromí a zabezpečení → „Přesto otevřít“.

Aplikace se aktualizuje sama: při spuštění a z menu („Zkontrolovat aktualizace…“) se podívá na `latest.json` v posledním Release a novou verzi po potvrzení nainstaluje. Aktualizace podepisuje build klíčem z tajemství repozitáře `TAURI_SIGNING_PRIVATE_KEY` (bez hesla), veřejná část je v `tauri.conf.json`. Při ztrátě klíče je potřeba nový pár a jedna ruční instalace.

Verze je v `src-tauri/tauri.conf.json`.
