# La mappa: come si prende

Il gioco legge il **pacchetto** della mappa, formato **1**. Il contratto è in
`docs/PACCHETTO.md`, `docs/CAMMINABILITA.md` e `docs/MATERIALI.md` della repo
`fmichael98/rimini`, ramo `insieme`.

**Ultima mappa provata: commit `014eade`, 30/12/2026.**

## Farsi il pacchetto

Dalla cartella della repo `rimini`, senza cambiare niente lì dentro:

```sh
scripts/pacchetto_mappa.sh /una/cartella/fuori      # oppure --leggera /una/cartella
```

Se la toolchain fissata non si scarica: `rustup override set stable` in quella
cartella. La prima volta dura qualche minuto. Il risultato, `rimini-mappa/`,
pesa circa 390 MB: **non entra in questa repo** (è in `.gitignore`). Va messo
nella radice della repo, accanto al programma, o indicato con `--map`.

## Regole

- La repo della mappa è in **sola lettura**: niente commit, push o flussi.
- La mappa cambia più volte al giorno. Nel codice **nessuna coordinata scritta
  a mano**: i posti si prendono per nome da `luoghi.json`.
- I campi sconosciuti si ignorano; una materia nuova è `Matter::Other`, una
  superficie nuova si disegna com'è. Un **formato** diverso da 1 si rifiuta.
- Un difetto della mappa non si aggira e non si corregge: si scrive in
  `SEGNALAZIONI-MAPPA.md` con est, nord e commit.

## Quando si passa a una mappa più nuova

1. `GAME_MAP=/…/rimini-mappa cargo test --release -p game-map -- --ignored --nocapture`:
   legge la città intera, dice materie sconosciute, bersagli, luoghi dove non
   si può stare.
2. Schermate di controllo (`docs/STRUMENTI.md`).
3. Si aggiorna il commit scritto qui sopra.
