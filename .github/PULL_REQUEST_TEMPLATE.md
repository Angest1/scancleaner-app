## What changes

<!-- One or two sentences. -->

## Checklist

For translations:

- [ ] I ran `pnpm check-translations` and it has no errors.
- [ ] I checked the app in that language.
- [ ] I only changed values: the keys and everything inside `{...}` are the same as in `en.json`.
- [ ] A new language is listed in `locales/index.json`.

For cleaners (`cleaners/apps/`):

- [ ] I ran `pnpm validate-cleaners` and `pnpm check-translations`; both pass.
- [ ] I tested that the app still works after cleaning those folders.
- [ ] I attached evidence (what I saw, on which Windows build) and every path is verified on a real computer. What I could not verify is `"enabled": false` with `TODO: verificar`.
- [ ] The cleaner is level `revisar` and only touches cache folders inside the folder of the app.
