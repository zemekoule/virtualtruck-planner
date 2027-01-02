# virtualtruck planner

Aplikace pro Euro Truck Simulator 2 a American Truck Simulator. V ETS2 z databáze autobusových linek poskládá vlastní linku město po městě nebo zájezd k památce a zapíše je do nového savu jako nabídku ve výchozím městě. V obou hrách zapíše vlastní zakázku pro kamion.

## Autobusy v ETS2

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

## Kamiony v ETS2 a ATS

- Zakázka se skládá z výchozí firmy, nákladu, cílové firmy, návěsu a naléhavosti. Nabízí se jen to, co podle dat hry může vzniknout: co firma odesílá, kdo to přijímá a který návěs to uveze. Náklady a návěsy z DLC, která hráč nemá, v nabídce nejsou.
- Náklad a cíl jde vybrat v libovolném pořadí, jeden seznam zúží druhý.
- Zapíše se do nového očíslovaného savu na trh nákladů (Freight Market) výchozí firmy. Jede se vlastním tahačem s návěsem firmy. Zakázky pro vlastní návěs, World of Trucks ani speciální přepravy planner nezapisuje. Dovednosti řidiče (ADR, dálkové a další zakázky) nekontroluje.
- Ikony u firem a nákladů ukazují, kde už hráč nakládal a vykládal a co už vezl. Berou se z deníku zakázek ve vybraném savu. Hotové firmy a náklady jde z výběru skrýt.
- Návěs planner vybere náhodně z těch, které náklad uvezou, a jde změnit.
- Do jednoho savu jde zapsat víc zakázek najednou: „Přidat do seznamu“ je dá do plánu, kde jdou upravit i odebrat, u jedné firmy nejvýš tolik, kolik má v savu míst. Plán platí jen pro vybraný save.
- V seznamu nákladů a u naplánovaných zakázek je obrázek nákladu. U zakázky se po kliknutí na název návěsu ukáže jeho kresba podle typu, počtu náprav a návěsů v soupravě. Obrázky nákladů patří hře, planner je proto čte z nainstalované hry a sám je neobsahuje. Hru hledá v knihovnách Steamu, složku jde změnit v Nastavení. Bez hry zůstane jen text.
- První zakázka platí 3 herní dny, každá další o den déle za každých započatých 800 km (asi 500 mil) zakázek před ní, čas na trajektech se přičítá.
- Vzdálenosti, které spočítala hra, si planner ukládá z otevřených savů do `ats-distances.json` a `eut2-distances.json` vedle uložených tras, v Nastavení je načte ze všech savů profilu. Když vzdálenost nezná, odhadne ji z mapy, v ETS2 i s trajektem. Odhad je v ETS2 méně přesný než v ATS (viz [docs](docs/freight-jobs.md)). Obojí jde před zápisem ručně upravit, hra podle vzdálenosti počítá odměnu.

Co víme o savu, nabídkách linek, nákladních zakázkách a herním čase, je v [`docs/`](docs/).

## Struktura

- `core/` – jádro v Rustu: dešifrování savu, úseky z databáze, zápis linky a nákladní zakázky, `core/data/` jsou data z obou her.
- `src/` – rozhraní (Vite + React + TS).
- `src-tauri/` – aplikace pro macOS (Tauri 2), volá jádro.
- `dev-server/` – jádro přes HTTP, aby rozhraní šlo při vývoji spustit v prohlížeči.

## Vývoj

Vše běží v Dockeru, na počítači není potřeba Rust ani Node.

```sh
docker compose up
```

Rozhraní je na http://localhost:5190. Do kontejneru se připojí složka ETS2 (výchozí `~/Library/Application Support/Euro Truck Simulator 2`, jinak `ETS2_DIR`) složka ATS (výchozí `~/Library/Application Support/American Truck Simulator`, jinak `ATS_DIR`), nainstalované hry jen pro čtení (výchozí složky Steamu, jinak `ATS_GAME_DIR` a `ETS2_GAME_DIR`) a složka s databází linek (výchozí `../linky`, jinak `LINES_DIR`). Složka, která na počítači není, musí v proměnné ukazovat na jinou existující (třeba prázdnou), jinak se kontejnery nespustí. **Zápis jde do skutečného profilu**, na zkoušení nastav `ETS2_DIR`, `ATS_DIR`, `LINES_DIR` a `ROUTES_DIR` na kopie. Vzdálenosti v `ROUTES_DIR` se mění už otevřením savu v plánování kamionů. Pozor na `docker compose run web …`: přes `depends_on` znovu vytvoří `server` s výchozí složkou ETS2, tedy se skutečným profilem – pouštěj s `--no-deps` a před zápisem ověř mount (`docker inspect`).

Rozhraní je dostupné jen z tohoto počítače: port 5190 je publikovaný na `127.0.0.1` a dev-server (8787) zůstává v síti Compose. Dev-server přijme jen `POST /api/<příkaz>` s `Content-Type: application/json`, objektem JSON v těle a `Origin` `http://localhost:5190` nebo `http://127.0.0.1:5190`; jinak vrátí chybu a příkaz nespustí. Kontrola původu chrání před cizími stránkami v prohlížeči, ne před programy na tomto počítači – ty se k rozhraní dostanou dál.

Uložené trasy a vzdálenosti se ve vývoji čtou a zapisují do stejné složky jako v aplikaci (jinak `ROUTES_DIR`).

Testy a kontrola Tauri části:

```sh
docker compose run --rm server cargo test
docker compose run --rm server cargo check -p virtualtruck-planner
```

## Mapa

Mapa je schematická (jen silnice a města), ne plná mapa z webové aplikace VirtualTruck: ta je pro desktopovou aplikaci příliš velká.

`src/map.json` (silnice a města) se generuje z výstupu parseru [TruckSim Maps](https://github.com/truckermudgeon/maps). Bez úprav padal na hře 1.61: v ATS na rychlostních limitech Idaha, v ETS2 na `def/world/model.stable.sii` a ikoně `weigh_ico`, je potřeba je přeskočit. Po aktualizaci hry nebo novém DLC:

```sh
npx parser -i "<instalace ETS2>" -o <složka>   # v klonu TruckSim Maps, Node ≥ 24
python3 tools/extract-map.py <složka>
python3 tools/extract-viewpoints.py <složka> "<instalace ETS2>"
```

`src/viewpoints.json` (památky zájezdů: český název, poloha, pobyt a otevírací doba) bere názvy a otevírací dobu z archivů hry a polohu z `europe-cutscenes.json`.

## Data pro kamiony

`core/data/<hra>-freight.json` (firmy, náklady, návěsy, limity států) čte nástroj přímo z archivů hry, `core/data/<hra>-roads.json` (silnice a trajekty pro odhad vzdálenosti) vzniká z výstupu parseru a příkazu `graph` generátoru TruckSim Maps. Hra je `ats`, nebo `eut2`, mapa k ní `usa`, nebo `europe`. Po aktualizaci hry nebo novém DLC:

```sh
python3 tools/extract-freight.py <hra> "<instalace hry>"
npx parser -i "<instalace hry>" -o <složka>   # v klonu TruckSim Maps, Node ≥ 24
npx tsx packages/clis/generator/index.ts graph -m <mapa> -i <složka> -o <složka>
node tools/extract-roads.mjs <hra> <složka>
```

## Build

Aplikaci pro macOS staví GitHub Actions (`.github/workflows/build.yml`) po pushi značky `v*`, `.dmg` je pak v Releases. Aplikace má jen ad-hoc podpis (bez účtu u Applu): při prvním spuštění ji povol v Nastavení → Soukromí a zabezpečení → „Přesto otevřít“.

Aplikace se aktualizuje sama: při spuštění a z menu („Zkontrolovat aktualizace…“) se podívá na `latest.json` v posledním Release a novou verzi po potvrzení nainstaluje. Aktualizace podepisuje build klíčem z tajemství repozitáře `TAURI_SIGNING_PRIVATE_KEY` (bez hesla), veřejná část je v `tauri.conf.json`. Při ztrátě klíče je potřeba nový pár a jedna ruční instalace.

Verze je v `src-tauri/tauri.conf.json`.
