# Provare il gioco

Serve un PC con Windows, una scheda video che regga Vulkan o DirectX 12 (il gioco è pensato per una RTX 3070 Ti) e circa 4 GB di memoria libera.

1. Scompatta tutto lo zip in una cartella. Se dentro non c'è `rimini-mappa`, scompatta lì anche lo zip della mappa: `3dgame.exe`, `assets` e `rimini-mappa` devono stare vicini.
2. Avvia `3dgame.exe`. Windows può dire che non conosce il programma: «Ulteriori informazioni», poi «Esegui comunque».
3. La città si prepara in qualche secondo; poi c'è il menu.

Se si chiude senza dire niente, aprilo da un terminale con `3dgame.exe --windowed --quality medium`.

## Che cosa si gioca

- **Tutti contro tutti**: tu e sette avversari guidati dal computer; vince chi arriva a 25.
- **A squadre**: Borgo contro Marina, cinque contro cinque; vince chi arriva a 50.
- **Poligono**: bersagli, e una prova a tempo di un minuto.

Ogni partita dura al massimo cinque minuti. Il luogo si sceglie dal menu: piazza Cavour, piazza Tre Martiri e gli altri posti con abbastanza spazio, oppure **Tutta la città**: si parte da un luogo a caso, senza confini, e gli avversari tornano sempre intorno a te. Di notte, o di giorno.

## Comandi

| Tasto | Che cosa fa |
|---|---|
| W A S D | muoversi |
| Maiusc | correre |
| Spazio | saltare; tenuto premuto, un balzo più alto |
| Ctrl | abbassarsi; in corsa, scivolare; in salto, tirare su le gambe e scavalcare |
| C | cannocchiale, finché si tiene; la rotella cambia l'ingrandimento |
| V | volo libero attraverso i muri: si va dove si guarda, Spazio sale, Ctrl scende, Maiusc corre. Nessuno ti vede né ti colpisce |
| Mouse sinistro / destro | sparare / mirare |
| R | ricaricare |
| 1, 2, Q | cambiare arma |
| F | torcia |
| M | la mappa grande, finché si tiene |
| Tab | classifica |
| E | dopo una partita: rivincita; al poligono: prova a tempo |
| T | al poligono: tornare al posto di tiro |
| F3 | fotogrammi al secondo e posizione in pianta |
| Esc | pausa, impostazioni, crediti |

Le impostazioni (mouse, campo visivo, volume, grafica) restano salvate in `%APPDATA%\3dgame\impostazioni.txt`.

## Opzioni da riga di comando

`--quality low|medium|high`, `--windowed`, `--size 1920x1080`, `--vsync`, `--map CARTELLA`, `--now` (salta il menu), `--mode tutti|squadre|poligono`, `--place "Piazza Tre Martiri"`, `--level facili|normali|difficili`, `--hour notte|giorno`, `--seed N`.

Chi cade nel fiume va a terra e rientra.

## La minimappa

In alto a sinistra, girata come si guarda. L'arancione sei tu; azzurri i compagni; rossi gli avversari, per due secondi dopo che hanno sparato.

## Che cosa ci serve sapere

- I numeri di **F3** in piazza Cavour e in piazza Tre Martiri, con la grafica alta e con la media.
- Se gli avversari sono troppo bravi o troppo scarsi: uno solo «facile» mette circa 15 secondi ad abbattere chi sta fermo allo scoperto, uno «normale» 5, uno «difficile» 2.
- Se gli spari e i passi suonano bene: qui nessuno li ha ancora ascoltati.
- Dove ci si incastra, o dove si incastra un avversario: F3 dà est e nord, bastano quelli.
