# Contributing to ScanCleaner

## Adding a translation

The texts of the app live in [`locales/`](locales), one JSON file per language. English (`en.json`) is the base: anything you leave out is shown in English, so an incomplete translation is welcome too.

1. **Fork** the repository and create a branch.
2. **Copy** `locales/en.json` to `locales/<code>.json`, where `<code>` is the language code, such as `fr.json` or `pt-BR.json`.
3. **Translate the values.** Do not change the keys, and keep everything inside `{...}` exactly as it is: the app replaces `{freedSize}` with the real value. You can move a variable to where the sentence of your language needs it.
4. **Add the language to the registry**, [`locales/index.json`](locales/index.json): add one line after the last language (line 3), with its code and its name in that language. Remember the comma at the end of the previous line:

   ```json
   {
     "en": "English",
     "es": "Español",
     "pt-BR": "Português (Brasil)"
   }
   ```

   Nothing else needs to change. The language selector and the Windows language detection both read this file.
5. **Open a pull request** and fill in its checklist.

Want a language but cannot translate it? Open an issue with the **Translation request** template.

### Check your translation

```powershell
pnpm install
pnpm check-translations
```

It compares each file with `en.json`. Variables that do not match and invalid files are errors. Missing and extra keys are only warnings. The same check runs on every pull request.

Then start the app with `pnpm tauri dev` and choose the language in **Settings → Language**. The rest of the setup is in the [README](README.md#development).

### Things to keep in mind

- **Plurals.** A text that depends on a number has two keys, `..._one` and `..._other`. Write the singular in the first and the plural in the second. If your language has a single form, use the same text in both.
- **Tags** such as `<b>…</b>` or `<code>…</code>` mark a part of the sentence that is shown differently. Keep them around the matching words.
- **Do not translate** product names (Windows, Docker, Steam), paths, commands, process names or anything written as code.
- **Numbers, sizes and dates** are formatted by the app for the active language. Do not write them by hand.
- **Encoding:** save the file as UTF-8.

## Changing a text

Change it in `en.json` and in every language you can write well. If the meaning changes, add a new key instead of reusing the old one, so the other languages show the English text until they are updated. Never build a sentence from fragments: write the whole sentence, with named variables.
