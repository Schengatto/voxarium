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
| `await voice.make(text)` | Gives `{ samples, rate, synthetic }` without playing them, for a game engine |
| `await voice.file(text)` | Gives a WAV file (a `Blob`), with the note that says it was made with AI |
| `voice.close()` | Frees the memory |

Options of `speak`: `speed` (0.5 to 2), `volume` (0 to 1), `queue: true` to wait for what is being said, `onSentence(text)` when each one starts.

Good to know:

- Browsers let a page speak only after the user has clicked or pressed a key once.
- The folder must come from a web server (also `localhost`), not from a `file://` address. `index.html` is a page to try the voice.
- With a content security policy, allow `script-src 'self' 'wasm-unsafe-eval'` and `worker-src 'self'`.
- It speaks Italian, in the neutral tone of the voice it learned from. Numbers, times, dates and prices are read in words.

## Rules to follow

- **Tell people that the voice is synthetic**, in words they see or hear at the latest when it first speaks, if it could be taken for a real person or if
  they are talking with it. In the European Union this can be a duty of whoever publishes the app, under Article 50 of the AI Act. For example: "The voice you hear is made with AI".
- **Leave the mark in.** Every sentence holds an inaudible mark that says it was made with AI. `voxarium check <file>` finds it, usually from
  about three seconds of speech. Do not remove it.
- **If it is the voice of a real person**, use it only for what they agreed to, and take it out of the app if they change their mind. Whoever has this folder
  can make the voice say anything: do not publish the folder on its own.
- The voice of a real person refuses sexually explicit text, and `speak` then fails with an error. Leave the check in: European law asks for it.
- Do not use it to deceive, to imitate someone, for sexual content, or for emergency, medical or safety announcements.
