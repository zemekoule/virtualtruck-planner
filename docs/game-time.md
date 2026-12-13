# Herní čas a časová pásma (ETS2)

Platí pro planner i webovou aplikaci [virtualtruck-app](https://github.com/zemekoule/virtualtruck-app).

- Herní čas (`game_time` v savu i v SDK) je v minutách.
- Časová pásma (z `def.scs`): `default_time_zone: 120` (CEST), `time_zone` v minutách u každé `country.data.*`:
  - Island 0,
  - Spojené království a Portugalsko 60,
  - Řecko, Bulharsko, Rumunsko, Pobaltí, Finsko, Turecko a Rusko 180,
  - Kaliningrad 120 (v `dlc_balt.scs`),
  - ostatní 120.
- Volba hry je `g_time_zones`.
- Save, SDK, vyhodnocení zakázky i jízdní řád jsou v CEST, hodiny na palubní desce ukazují místní čas (Island = CEST − 2 h). Místní čas = CEST + (`time_zone` − 120). Časy v savu se nepřepočítávají, vyhodnocení s nimi sedí.
- Den v týdnu: herní den 0 = pondělí (`floor(game_time / 1440) % 7`). Ověřeno jen jedním údajem (game_time 2605637 = čtvrtek 11:17), proto ho používá jen planner, ne server.
