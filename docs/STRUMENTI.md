# Strumenti

## Controlli

```sh
cargo xtask check --core   # formato, lint, test, architettura: senza Bevy, un minuto
cargo xtask check          # tutto, come la CI
cargo xtask arch           # solo chi dipende da chi
```

## Guardare il gioco senza una persona

```sh
cargo run --release -- --map /…/rimini-mappa --now --capture captures \
    --capture-at 1,1.4 --script aim --size 1600x900 --quality high
```

Il gioco disegna `--capture-fps` fotogrammi per ogni secondo **di gioco**, per
quanto sia lenta la macchina, salva le schermate nei momenti chiesti ed esce.
`--script`: `look` (fermo), `fire` (spara dal fianco), `aim` (mira e spara),
`burst` (dodici colpi, poi fermo: si guardano i segni), `pistol`, `reload`,
`run` (comincia la prova), `bot` (gioca da solo una partita), `watch` (gira
intorno al primo avversario: per guardare figure e animazioni). `--mode`,
`--place`, `--hour` e `--level` scelgono la partita; senza `--now` si vede il
menu. `--start EST,NORD,DIREZIONE,SU` sceglie il punto.

**Senza scheda video** (le sessioni cloud) serve un Vulkan software e uno
schermo finto:

```sh
apt-get install -y mesa-vulkan-drivers libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
xvfb-run -a cargo run --release -- …
```

Ogni fotogramma dura da mezzo secondo a due: `--capture-fps 6` basta quasi
sempre. I tempi non dicono niente sulle prestazioni: quelle si misurano
su un PC vero, con F3. Le schermate si guardano **prima** di dire che una cosa
grafica funziona.
