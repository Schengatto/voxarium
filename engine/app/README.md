# {name}, an instant voice

Reads any text at once, inside your app: nothing to record, no server, no graphics card. Made with [Voxarium](https://github.com/Schengatto/voxarium).

Copy this folder among the public files of your app, then:

```js
import { loadVoice } from './voice/voxarium-voice.js';

const voice = await loadVoice();                 // once, when the app starts: about 50 MB, then the browser keeps them
button.onclick = () => voice.speak('Ciao!');     // starts talking right away
```

| Call | What it does |
|---|---|
| `await voice.speak(text, options)` | Says the text, one sentence after the other. Resolves with `true` when it is over, `false` if something stopped it |
| `voice.stop()` | Stops at once |
| `await voice.make(text)` | Gives `{ samples, rate }` without playing them, for a game engine or a file |
| `voice.close()` | Frees the memory |

Options of `speak`: `speed` (0.5 to 2), `volume` (0 to 1), `queue: true` to wait for what is being said, `onSentence(text)` when each one starts.

Good to know:

- Browsers let a page speak only after the user has clicked or pressed a key once.
- The folder must come from a web server (also `localhost`), not from a `file://` address. `index.html` is a page to try the voice.
- With a content security policy, allow `script-src 'self' 'wasm-unsafe-eval'` and `worker-src 'self'`.
- It speaks Italian, in the neutral tone of the voice it learned from. Numbers, times, dates and prices are read in words.
- Tell people that the voice is synthetic: in the European Union the AI Act asks for it.
