# Voxarium

Voci espressive in trenta lingue, inventate o clonate, generate sul tuo computer. Interfaccia in italiano e inglese.
Scritto in Rust: niente Python, niente CUDA da installare, nessun abbonamento. Dopo il primo download funziona senza internet.

Creato da [Enrico Schintu](https://enricoschintu.com).

## Per cominciare

**Windows**: estrai la cartella e apri `voxarium.exe` (`WebView2Loader.dll` deve restargli accanto). L'app non è firmata: se Windows avvisa,
"Ulteriori informazioni", poi "Esegui comunque".

**Linux** (Ubuntu 24.04 o successivo): `chmod +x voxarium && ./voxarium`. Si apre in una finestra di Chrome, Chromium, Edge o Brave, altrimenti nel browser predefinito.

**iPhone, iPad, Android**: il modello è troppo grande per un telefono, quindi lavora il computer. Dalla pagina "Telefono" accendi l'accesso,
inquadra il codice QR e aggiungi la pagina alla schermata Home. Serve la stessa rete Wi-Fi. È spento finché non lo accendi tu.

**macOS**: il codice lo prevede, ma va compilato su un Mac e non è stato provato.

Al primo avvio scegli dove salvare i modelli (circa 6 GB). Serve una scheda video con Vulkan e circa 10 GB di memoria libera.

## Condividere le voci

"Esporta un set" crea un file `.voxarium` con le voci scelte. Chi lo riceve usa "Importa un set" o lo trascina nella pagina Voci.
Condividi una voce clonata solo se la persona è d'accordo.

## Le voci dentro Claude (MCP)

Dalla pagina "Claude" premi "Collega", poi chiudi e riapri Claude Desktop. Per Claude Code:

    claude mcp add --scope user voxarium -- "C:\percorso\voxarium.exe" mcp

L'app può restare chiusa: Claude la avvia in sottofondo e dopo 20 minuti di inattività si spegne liberando la GPU.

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
Argomenti: `mcp` server per Claude, `--server` senza finestra. `VOXARIUM_FINTO=1` usa un motore di prova per lavorare sull'interfaccia.

## Licenze

VoxCPM2 e voxcpm-rs: Apache-2.0. Whisper: MIT. LAME (MP3): LGPL. Caratteri Bricolage Grotesque, Literata, Cinzel: OFL.
Dichiara che l'audio è sintetico quando lo pubblichi.
