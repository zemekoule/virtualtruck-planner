# Dovednosti řidiče autobusu a časy úseků (ETS2)

## Dovednosti (`skills.data`)

Všechny mají 3 stupně (`mírné` / `náročné` / `obtížné` u typů zakázek).

| dovednost | co dělá | stupeň 1 / 2 / 3 |
|---|---|---|
| Delší služby | max. zastávek na lince, bonus za delší linky | 4 / 6 / 8 zastávek (pak neomezeně), +5 / 10 / 15 % XP i odměny |
| Náročné jízdní řády | zakázky s kratší dobou mezi zastávkami | čas −5 / 10 / 15 %, XP +10 / 20 / 40 % |
| Prémiové služby | zakázky s přísnějšími postihy | penalizace +20 / 40 / 60 %, odměna +10 / 20 / 30 % |
| Pohodlná jízda | zakázky vyžadující plynulejší jízdu | citlivost (nejspíš limit zrychlení) −10 / 20 / 30 %, XP i odměna +5 / 10 / 15 % |
| Miláček cestujících | vyšší spokojenost při bezchybné jízdě | odměny spokojenosti +10 / 20 / 30 % |
| Úsporná jízda | nižší spotřeba paliva | −10 / 20 / 30 % |

- Počet dovedností vyžadovaných jednou zakázkou má váhy 2 : 1 : 1 : 1 (`bus_job_skill_count_weights`, nejspíš pro 0–3 dovednosti).
- Nabídka má `tight_schedule_rank`, `satisfaction_decrease_rank` a `low_acceleration_rank` (0–3). Že jde o požadované dovednosti řidiče, je zatím jen odhad.
- SDK typ zakázky podle dovedností neposílá (v konfiguraci `bus_job` nic takového není).

## Časy úseků podle `tight_schedule_rank`

- Úsek město → město má ve všech nabídkách stejnou vzdálenost, `targets_base_times` i `targets_ferry_times`. `targets_times` závisí jen na `tight_schedule_rank` (např. Praha → Drážďany 100 / 95 / 90 / 85 min pro rank 0–3). Ověřeno na 6 528 kombinacích úsek + rank.
- Vztah mezi ranky (1 711 dvojic měst se všemi čtyřmi ranky): `čas(r) ≈ (čas(0) − trajekt) × (1 − 0,05 × r) + trajekt`, čas na trajektu se nezkracuje.
- S odchylkou do ±5 min sedí u všech, přesně jen asi u poloviny: hra zaokrouhluje na 5 min z mezivýsledku, který v savu není. Chybějící ranky proto planner nedopočítává a bere jen časy, které hra opravdu nabídla.
