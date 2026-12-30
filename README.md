![Lafz: say it, Lafz writes it](store/feature.png)

# Lafz

Voice typing and a keyboard for Hindi, English and Hinglish. Speak, and finished text appears wherever you were typing. Speech recognition, grammar and translation run on your own phone, with no internet.

<p>
<img src="store/phone1.png" width="19%" alt="Speaking into the Lafz keyboard">
<img src="store/phone2.png" width="19%" alt="Translating with one tap">
<img src="store/phone3.png" width="19%" alt="Typing with word suggestions">
<img src="store/phone4.png" width="19%" alt="Choosing the keyboard or the floating bubble">
<img src="store/phone5.png" width="19%" alt="The home page in the dark theme">
</p>

What changed in each release is in the [changelog](CHANGELOG.md). What Lafz does with your data is in the [privacy policy](PRIVACY.md). There is also a Windows program, which is not being worked on now.

## On Android

Open Lafz after installing it, and it walks you through the setup. It needs Android 8 or later on a 64-bit ARM phone. There are two ways to use it, alone or together:

**The keyboard** is for typing and talking.

- Tap the leaf to talk hands-free, or hold it and let go to finish. In settings, the keyboard can open with the big leaf instead of the keys.
- Your words appear while you talk, and are put right when you finish.
- The globe changes the language of the keys. Hold it for your other keyboards. In settings, choose how to type Hindi: with Hindi letters, or in English letters (namaste becomes नमस्ते).
- Words are suggested and slips corrected as you type; delete, right after a correction, brings your own word back. Slide over the letters to write a word in one stroke, along the space bar to move the cursor.
- **Translate** turns the text in the box, or the selected part, into English, Hinglish or हिन्दी. **Fix** corrects its spelling, grammar and marks. Both can be undone.
- Hold the comma for emoji.

**The floating bubble** is for those who keep their own keyboard. The leaf appears when any keyboard opens. Tap it, talk, and tap ✓; or hold it while you talk. Drag it anywhere, or down to "Hide for 10 minutes". It is an accessibility service, because Android lets only those see that a keyboard is open and write into another app's text box. It hides in password boxes and in banking and payment apps. If Android says "Restricted setting", open App info, tap ⋮ and allow it.

Change your mind at any time in **Settings**, under "Use Lafz as": keyboard, bubble or both. It shows what the phone still has to allow, with a button for each.

In the app and on the keyboard's voice panel, choose what comes out: Auto writes the language you speak; English, Hinglish and हिन्दी translate into that one.

The app also keeps what you said (**Home**), the names and snippets it should know (**Words**) and how it writes in each kind of app (**Tone**). It has no internet permission, so it cannot send anything. In password boxes it does not listen, and it keeps no history where an app asks keyboards not to learn, such as private browsing.

## On Windows

Hold **Ctrl + Win**, speak, let go.

- **Hold Ctrl + Win** to talk. **Tap it twice** to talk hands-free, and once more to finish. **Esc** cancels.
- Choose Auto, English, Hinglish or हिन्दी on the Home page or from the tray icon.
- **Dictionary**: names it should know. **Snippets**: say "my address", get the whole address. **Tone**: formal in email, casual in WhatsApp, or however you set it.
- Things you can say: "comma", "full stop", "question mark", "new line", "new paragraph", "scratch that", "smiley emoji", "number one … number two …", "पूर्ण विराम", "नई लाइन".
- **Claude polish** (Settings, off by default) sends the text, never the sound, to Anthropic for one more edit with your own API key. The default model, Opus 5.6, needs 30-day data retention on your account. If Claude is slow or its answer is not the same message, Lafz pastes its own version. For a refusal, a second Claude model is tried on the server (`fallbacks`).

## Building it

`vendor/tinyasr` is `src/`, `include/` and the license files of [tinyasr](https://github.com/dkaraush/tinyasr). It has two changes (December 2026), marked `Lafz`. In `src/file.rs`, when audio arrives live, the last 10 seconds are kept even if the speech detector heard no voice in them; without it, whole sentences could go missing. And `Transcription` and `ParaState` can be cloned, so that the last sentence is already recognized while the speaker pauses.

The models are too big for this repository. `sh tools/get_models.sh` downloads them into `models/` and checks them: tinyasr's for speech, and the Hindi–English and English–Hindi ones of Firefox Translations.

Tests of the engine: `cargo test --release -p lafz-core`

Android, with Rust, JDK 17 or later, and the Android SDK and NDK:

```
rustup target add aarch64-linux-android x86_64-linux-android
sh tools/get_models.sh
sh tools/android_engine.sh
cd android
./gradlew assembleRelease
```

The release is signed with the debug key of the computer it is built on, which is enough to install it by hand. [RELEASING.md](RELEASING.md) has the steps for a store release.

Windows, with Rust and the Visual Studio C++ tools:

```
cd app
npx @tauri-apps/cli@2 build
```

- `core/`: hearing (`asr.rs`) and writing: `format.rs`, `grammar.rs`, `numbers.rs`, `translit.rs`, `devanagari.rs`, `hindi.rs`; translation (`translate.rs`, `compose.rs`); suggestions and gliding (`words.rs`)
- `android/`: the Android keyboard and app, in Kotlin with Compose; `mobile/` connects them to the engine
- `app/`: the Windows program and its window (`ui/`)
- `tools/build_lexicon.py`: makes the Hinglish spelling list; `tools/build_words.py`: the lists for typing and for turning English letters into Hindi

To test without a microphone on Android, install a debug build and put 16 kHz 16-bit mono samples in its `files/say.pcm`; its `TryActivity` has text boxes of every kind. On Windows, build with `--features test-mic` and set `LAFZ_TEST_WAV` to a 16-bit mono WAV file.

## License and credits

The license texts of the fonts, icons and the silence detector are in [licenses](licenses/).

GPL-3.0-or-later, because tinyasr is: if you give the app to others, give them its source code too. tinyasr's authors [also allow](vendor/tinyasr/LICENSE-EXCEPTION.md) sharing it through app stores.

- [tinyasr](https://github.com/dkaraush/tinyasr) and its models, GPL-3.0-or-later. The models were trained mainly on YODAS v3 (ESPnet, CC BY 3.0).
- [Silero VAD](https://github.com/snakers4/silero-vad), MIT
- Hinglish spellings, adapted from [Dakshina](https://github.com/google-research-datasets/dakshina) (Google, CC BY-SA 4.0) and [Aksharantar](https://huggingface.co/datasets/ai4bharat/Aksharantar) (AI4Bharat, CC BY 4.0 and CC0), with word counts by Peter Norvig (MIT). `core/data/hinglish_lexicon.tsv` is under CC BY-SA 4.0.
- Translation models by [Mozilla](https://github.com/mozilla/firefox-translations-models), MPL 2.0
- Words for typing (`core/data/typing.tsv`, `core/data/devanagari.tsv`, under CC BY-SA 4.0), from the Android Open Source Project's English word list (Apache 2.0), [FrequencyWords](https://github.com/hermitdave/FrequencyWords) made from OpenSubtitles (CC BY-SA 4.0), [Tatoeba](https://tatoeba.org) (CC BY 2.0), Dakshina and Aksharantar
- Icons adapted from [Lucide](https://lucide.dev), ISC
- [Eczar](https://github.com/rosettatype/eczar) by Rosetta, SIL Open Font License 1.1
- [Anek Devanagari](https://github.com/google/fonts/tree/main/ofl/anekdevanagari) by Ek Type, SIL Open Font License 1.1
