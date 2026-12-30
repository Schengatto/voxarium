# Privacy

Last updated: 30 December 2026

**In short:** Voxarium has no accounts, no advertising and no telemetry. Your text, recordings and voices stay on your computers. The author never
receives them.

## The program

Everything you create is saved in the data folder on your computer. The program connects to the internet only for this:

| When | To whom | What they receive | How to avoid it |
|---|---|---|---|
| When you download a model, or add one by its address | [Hugging Face](https://huggingface.co/privacy) | Your IP address and which model files you download | Copy the models by hand |
| When you download a model that runs with llama.cpp, the first time | GitHub | Your IP address | Use VoxCPM2 full |
| The first time you make an instant voice | [jsDelivr](https://www.jsdelivr.com/terms/privacy-policy), [PyPI](https://policies.python.org/pypi.org/Privacy-Notice/), [PyTorch](https://pytorch.org), GitHub and Hugging Face | Your IP address and which tools you download. Not your voice: the training happens on your computer | Do not make instant voices |
| The first time you remove music from a recording | GitHub | Your IP address. Not your recording: it is cleaned on your computer | Remove only the noise, or clean it elsewhere |
| Once a day, to look for updates, new models and the list of who contributes to the project | [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) | Your IP address and the version you use | **Settings**, turn off the check |
| When you confirm an update | GitHub | Your IP address and the version you download | Update by hand |

To suggest a model, Voxarium reads the amount of memory, the number of processors and the name of the graphics card. They stay on your computer.

These companies handle that data under their own policies. The author sees only the public number of downloads.

With **Network** access on, the devices that have your key can use the voices and scripts saved on your computer. The key works only on private
networks, and the connection is not encrypted.

An AI agent that you connect receives the names and descriptions of your voices, and handles them under the policy of its provider.

The Network page shows the addresses of the devices that connected since access was turned on. They are kept in memory only, and forgotten when Voxarium closes.

An instant voice works inside the app that contains it, without sending text or sound anywhere. The apps are made by others and have their own rules.

## Voices of other people

The recording of a voice is personal data. If you clone the voice of someone else you decide how it is used, so it is up to you to have their
permission, tell them what you will do with it, and delete it when they ask. Purely personal or household use is outside the scope of the GDPR,
but publishing the audio usually is not.

Making an instant voice also saves the sentences it learned from, in the folder of the voice. **Delete** under the instant voice removes them, and so does deleting
the voice. Packages already copied into an app stay there.

To delete a voice, open **Voices** and press **Discard voice**. It moves to the `cestino` folder in the data folder, unless you choose to delete it for
good, which also removes its earlier copies from there. Audio already exported, voice sets already shared and backups are not touched.

## The website

The [download page](https://schengatto.github.io/voxarium/) has no cookies and no analytics. It is hosted by GitHub Pages, which records the IP
addresses of visitors for security, and your browser asks GitHub for the number of the latest version.

## Contact

For questions, or to exercise your rights over data you have sent to the author, such as a message, write through
[enricoschintu.com](https://enricoschintu.com). If you open an issue on GitHub, what you write is public: do not include recordings or personal data.
You can also complain to the data protection authority of your country, in Italy the [Garante](https://www.garanteprivacy.it).
