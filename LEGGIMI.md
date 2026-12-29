# Voxarium

Voci espressive in trenta lingue, inventate o clonate, generate sul tuo computer. Interfaccia in italiano e inglese.
Scritto in Rust: niente Python, niente CUDA da installare, nessun abbonamento. Dopo il primo download funziona senza internet.

Creato da [Enrico Schintu](https://enricoschintu.com).

## Per cominciare

**Windows**: estrai la cartella e apri `voxarium.exe`. L'app non è firmata: se Windows avvisa,
"Ulteriori informazioni", poi "Esegui comunque".

**Linux** (Ubuntu 22.04 o successivo): `chmod +x voxarium && ./voxarium`. Si apre in una finestra di Chrome, Chromium, Edge o Brave, altrimenti nel browser predefinito.

**iPhone, iPad, Android**: il modello è troppo grande per un telefono, quindi lavora il computer. Dalla pagina "Telefono" accendi l'accesso,
inquadra il codice QR e aggiungi la pagina alla schermata Home. Serve la stessa rete Wi-Fi. È spento finché non lo accendi tu.

**macOS**: il codice lo prevede, ma va compilato su un Mac e non è stato provato.

Al primo avvio scegli dove salvare i modelli (circa 6 GB). Serve una scheda video con Vulkan e circa 10 GB di memoria libera.

## I personaggi

Ogni voce ha un attore, scelto fra 72 in base a età, sesso, timbro e stile che hai chiesto (per una voce clonata conta l'intonazione della
registrazione). Puoi cambiarlo quando vuoi: è solo l'aspetto, la voce resta la stessa. Quando provi una voce il suo personaggio sale sul palco
e recita, con il testo nella nuvoletta. Nello Studio, ascoltando tutto il copione, gli attori si danno il cambio.

## Condividere le voci

"Esporta un set" crea un file `.voxarium` con le voci scelte. Chi lo riceve usa "Importa un set" o lo trascina nella pagina Voci.
Condividi una voce clonata solo se la persona è d'accordo.

## Le voci per gli agenti (MCP)

Un solo processo in sottofondo, il **servizio**, tiene voci, coda e modello. La finestra, il telefono e gli agenti si collegano a lui: puoi
chiudere la finestra e gli agenti continuano a generare. Se il servizio è spento, parte da solo alla prima richiesta di un agente.
Dopo dieci minuti senza lavoro libera la scheda grafica, ma resta in ascolto.

- **Claude Desktop**: dalla pagina "Agenti" premi "Collega", poi chiudi e riapri Claude.
- **Claude Code**: `claude mcp add --scope user voxarium -- "C:\percorso\voxarium.exe" mcp`
- **Altri agenti**: comando `voxarium mcp` (stdio), oppure l'indirizzo `http://127.0.0.1:8765/mcp` con il servizio già acceso.
  L'indirizzo risponde solo su questo computer. Se la porta 8765 è occupata cambia: la pagina "Agenti" mostra quello giusto.

| Comando | A che serve |
|---|---|
| `voxarium` | Apre la finestra |
| `voxarium daemon` | Avvia solo il servizio, senza finestra |
| `voxarium status` | Dice se è acceso, dove risponde e se sta lavorando |
| `voxarium stop` | Lo ferma, per esempio prima di sostituire il programma con una versione nuova |

Dalla pagina "Agenti" puoi anche farlo partire insieme al computer.

| Strumento | A che serve |
|---|---|
| `list_voices` | Voci salvate, toni e lingue |
| `generate_voices` | Un file per battuta nella cartella indicata, più l'indice `voices.json` |
| `job_status` | Avanzamento dei lavori lunghi |
| `get_audio` | Contenuto di un file, se Claude non vede il disco |

Ripetendo la richiesta si rigenera solo ciò che è cambiato. I file non creati da Voxarium non vengono sovrascritti senza permesso esplicito.

## Lingue

Arabo, birmano, cinese, coreano, danese, ebraico, filippino, finlandese, francese, giapponese, greco, hindi, indonesiano, inglese, italiano,
khmer, lao, malese, norvegese, olandese, polacco, portoghese, russo, spagnolo, svedese, swahili, tedesco, thailandese, turco, vietnamita.
Numeri, ore e importi vengono riscritti in parole solo in italiano; nelle altre lingue li legge il modello.

## Dove sono i dati

Windows `%LOCALAPPDATA%\Voxarium`, Linux `~/.local/share/voxarium`. Contiene voci, progetti, pronunce, toni e un `cestino`.
Le voci della versione Python si riusano copiando le loro cartelle dentro `voci`.

## Compilare dai sorgenti

    cargo build --release

Rust 1.89 o successivo. `cargo test` prova audio, testo e trascrizione. `vendor/` contiene due librerie con piccole correzioni: `voxcpm-rs`
(contesto del decodificatore quando si prosegue da un campione, contatore di avanzamento) e `burn-store` (compatibilità con `zip`).
`VOXARIUM_FINTO=1` usa un motore di prova per lavorare sull'interfaccia.

## Licenze

VoxCPM2 e voxcpm-rs: Apache-2.0. Whisper: MIT. LAME (MP3): LGPL. Caratteri Bricolage Grotesque, Literata, Cinzel: OFL.
Dichiara che l'audio è sintetico quando lo pubblichi.
