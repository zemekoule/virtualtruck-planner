# Nákladní zakázky (ATS i ETS2)

Pravidla jsou z definic hry (ATS 1.62) a porovnaná s 54 836 nabídkami, které hra sama vytvořila v savech jednoho profilu (prosinec 2026). ETS2 1.62 má stejná pravidla: sedí u všech 65 184 nabídek z 24 savů jednoho profilu (leden 2027), počet kusů se liší u 2. Co je v ETS2 jinak, je u jednotlivých částí.

## Nabídka v savu

- Firma ve městě je `company : company.volatile.<firma>.<město>`, její nabídky jsou v `job_offer[]`, každá je `job_offer_data`. Prázdné místo má `cargo: null`.
- `target` je `"<firma>.<město>"`, `urgency` 0 běžná, 1 důležitá, 2 spěšná, `shortest_distance_km` je v km i v ATS.
- `expiration_time` je stejný jako čas `economy_event` s `unit_link` té firmy a `param` = pořadí nabídky. Při změně se musí posunout obojí a fronta `economy_event_queue` znovu seřadit.
- `company_truck` je tahač pro rychlou zakázku. Náklady s `overweight: true` ho mají vždy z `heavy/…`.
- `fill_ratio` je vždy 1, `trailer_place` 0.
- `cargo_offer_seeds[]` jsou nejspíš nabídky pro vlastní návěs (Cargo Market), planner je nečte ani nemění.

Ověřeno ve hře (ATS, 26. 12. 2026): zakázka zapsaná do prázdného místa se objevila na trhu nákladů, šla převzít i doručit. SDK hlásilo zapsanou vzdálenost jako `planned_distance.km`, odměna přišla celá. V ETS2 (1.62, 2. 1. 2027) stejně dopadla zakázka s trajektem: za trajekt se platila zapsaná cena a do vzdálenosti se nepočítal.

## Co hra dovolí

- Náklad musí být v `def/company/<firma>/out` výchozí a v `…/in` cílové firmy. Firma ve městě je, když má soubor v `…/editor`.
- Návěs musí mít `body_type` z `body_types` nákladu. Nabídky používají jen návěsy z `def/vehicle/trailer_storage*.sii` a návěsy v `def/cargo/<náklad>/`, ostatní jsou pro prodejce a provoz.
- Dvojice návěsů se stejnou definicí, z nichž jeden má `oversize: true` (cedule), se dělí podle `oversize` nákladu.
- `country_validity` návěsu musí obsahovat výchozí i cílový stát.
- `maximum_distance` nákladu je v km.
- `allowed_trailer_length` depa (`def/world/prefab*.sii`, 487 z 2193 dep) hra v nabídkách nedodržuje: asi 2 % z nich mají návěs delší, než je limit výchozího nebo cílového depa. Planner ho proto nehlídá.
- Archivy všech DLC jsou nainstalované, i když je hráč nemá. Co má, je v `dependencies[]` v `info.sii` (`dlc|<id>|` nebo `rdlc|<id>|`, id z manifestu archivu). Náklady `x_…` jsou z vánoční akce.
- V definicích ETS2 se velikost písmen v názvu státu liší (`country: Hungary` u města, `country.data.hungary`).

## Počet kusů

Menší z hodnot, zaokrouhleno dolů:

- objem návěsu / objem kusu,
- (`gross_trailer_weight_limit` − váha návěsu) / váha kusu,
- (limit státu − 10 000 kg − váha návěsu) / váha kusu, pro výchozí i cílový stát; limit je `mass_limit_per_axle_count` pro počet náprav návěsu + 2. Pro `overweight` neplatí.

Tahač 10 t se 2 nápravami je odhadnutý z nabídek, ne z definic. V ATS sedí u 99,8 % nabídek. Zbylé, které jsme prošli, vedou do Jižní Dakoty nebo z ní a hra v nich naložila méně, proč, z dat nevíme. Když nevyjde ani jeden kus, hra návěs nenabídne. Návěsy pro jediný náklad (bez `chain_type`) mají místo objemu 100 kusů, limity hmotnosti platí i pro ně. Objem a váha jsou ve hře čísla s jednoduchou přesností, na hraně to rozhoduje o posledním kusu.

## Vzdálenost

- V definicích není. Stejná dvojice firem ji má v nabídkách skoro vždy stejnou, mezi stejnými městy se podle firem liší i o desítky km.
- Planner ji sbírá ze savů do `ats-distances.json` vedle uložených tras. ETS2 má vlastní soubor `eut2-distances.json`. Nabídky, které planner sám zapsal s odhadem nebo s ručně upravenou vzdáleností, přeskakuje.
- Neznámou odhadne nejkratší cestou po silnicích mapy (měřítko 1 : 20, ve městech 1 : 3). Proti nabídkám hry je medián chyby 3 %, u desetiny přes 9 %, na krátkých cestách i víc.
- Měřítko ETS2 je odvozené z nabídek: 1 : 19, ve Spojeném království 1 : 15. Medián chyby je 5 %, u desetiny nabídek přes 18 %.

## Trajekty

- Délku trajektu hra do `shortest_distance_km` nepočítá. `ferry_time` (minuty) a `ferry_price` jsou součty přes všechny trajekty cesty, hodnoty spojení jsou v definicích. V ETS2 má trajekt asi 42 % nabídek, v ATS jen výjimečně.
- Podle čeho hra mezi trajektem a silnicí vybírá, nevíme. Planner počítá minutu na trajektu jako kilometr. Stejný trajekt jako hra (nebo stejně jako ona žádný) tak vyjde asi u 92 % nabídek.
- `core/data/ats-roads.json` trajekty zatím nemá, odhad v ATS je proto nezapíše.

## Čas

Nabídky hry v savech platily nejvýš asi 30 hodin. Zakázka s platností 3 dny ve hře fungovala, delší planner zapisuje u dalších zakázek v plánu a ve hře ověřená není.

Základní pásmo ATS je MDT (`default_time_zone: -360` v `def/economy_data.sii`), státy mají vlastní. Planner ukazuje čas savu v MDT a den v týdnu počítá stejně jako v ETS2 (den 0 je pondělí). Ve hře to v ATS ověřené není. ETS2 má CEST, viz [herní čas](game-time.md).

Další zakázka v plánu platí o den déle za každých 800 km té předchozí, čas na trajektech se přičítá.

## Obrázky nákladů

- Jsou v `material/ui/cargo_icons/` v `base.scs` a archivech DLC. Definice nákladu na obrázek neodkazuje, soubor `<náklad>.mat` má stejný název jako náklad a jeho `source` ukazuje na `.tobj`, který se může jmenovat jinak (`milk_t` → `milk`).
- Všechny mají 122 × 96 bodů, BGRA bez další komprese textury, řádky zarovnané na 512 bajtů, v archivu zabalené GDeflate.
- V ATS 1.62 ho nemají `battery`, `chem_granule`, `ethanol` a `sulfur`, v ETS2 čtyři z 397 nákladů.
- Pro návěsy má hra jen tři obecné symboly.

## Soupravy návěsů

V ATS:

`axles` je součet náprav celé soupravy včetně podvozků mezi návěsy. `double` a `triple` mají samé krátké návěsy s jednou nápravou, `rmdouble` dlouhý vpředu a krátký za ním, před každým dalším návěsem je podvozek s jednou nápravou. U `lowboy` je návěs jen jeden: `double_2_3` má před ním podvozek se 2 nápravami, `triple_2_2_2` a `triple_3_3_3` podvozek před ním i za ním.

V ETS2 podvozek mezi návěsy není. `double_3_2` je dlouhý návěs se 3 nápravami a za ním krátký přívěs se 2 nápravami uprostřed, `b_double` krátký návěs vpředu a dlouhý za ním, oba se 3 nápravami.
