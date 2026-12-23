---
name: android-hardening
description: Secure and prepare Android apps and games - manifest and network config, secrets, local storage, deep links, foreground location services, privacy and consent, ads SDK settings, APK sideload distribution and later Play readiness. Read before changing manifests, permissions, SDKs, signing or release channels.
metadata:
  kind: guardrail
  pack: mobile
---

# Android Hardening Guardrail

## Purpose & Scope

An APK is a public artifact that can be decompiled and repackaged. Anything inside it is readable, every request can be replayed, and every deep link is untrusted input. This skill covers the client side; the matching server controls live in the other guardrails.

## Applies When

Native Android apps (driver app, transit game), WebView wrappers, ad or analytics SDKs, background location, deep links from messaging apps, release and distribution changes.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-03.1 | Release builds set `debuggable=false`, `allowBackup=false` (or restrictive data extraction rules), `usesCleartextTraffic=false` and a network security config without user-installed CA trust | H |
| OPS-03.2 | Components are `exported=false` unless required; exported ones check caller and input | H |
| OPS-03.3 | Deep links and App Links are verified (`autoVerify`, `assetlinks.json`); parameters from links (including those opened from WhatsApp) are validated server-side and never trusted | H |
| OPS-03.4 | No secrets in the APK (`BuildConfig`, resources, assets); the app obtains short-lived tokens from the backend; keystore files and `local.properties` are out of git | C |
| OPS-03.5 | Tokens and personal data at rest use Keystore-backed encryption; logs contain no tokens or coordinates in release builds | H |
| OPS-03.6 | R8 shrink and obfuscation are enabled for release; verbose logging is stripped | M |
| OPS-03.7 | Server-side authorization, rate limits and validation are assumed absent in the client; the app never enforces entitlement alone | H |
| OPS-03.8 | Location: minimum permissions, foreground service with the `location` type and a persistent notification while tracking, stops when the session ends, rationale shown before the permission request | H |
| OPS-03.9 | Privacy: policy URL in the app, in-app account deletion, accurate store data declarations, consent flow for analytics or ads before SDK initialization | H |
| OPS-03.10 | Ads and games: child-directed and under-age flags follow the age gate; personalized ads need consent; data-license credits for GTFS and map providers appear in an in-app screen | H |
| OPS-03.11 | Sideloaded APK distribution: signing key custody with offline backup, HTTPS download with a published SHA-256 checksum, minimum-version enforcement through the API and a server-side kill switch for compromised builds | H |
| OPS-03.12 | Play readiness (when the developer account exists): target API level, App Bundle, data safety form, background location declaration and testing requirements are checked at submission time | L |
| OPS-03.13 | WebViews, if any, disable file access and unneeded JavaScript bridges and restrict navigation to an origin allowlist | H |
| OPS-03.14 | Third-party SDKs are inventoried, minimal, pinned and covered by Gradle dependency verification and vulnerability checks | M |

## Detection

- Read `AndroidManifest.xml`, `network_security_config.xml`, `build.gradle(.kts)` and proguard rules.
- `rg -n "API_KEY|SECRET|TOKEN|password|http://" app/src` and decompile the release APK (`apktool`, `jadx`) to search strings.
- Test deep links with crafted intents using `adb shell am start`.

## Fix Recipes

- Manifest: `android:allowBackup="false"`, `android:networkSecurityConfig="@xml/network_security_config"`, `android:exported` set explicitly on every component.
- Tokens: `EncryptedSharedPreferences` or DataStore with Tink backed by Android Keystore; refresh through the API.
- Foreground service: declare `foregroundServiceType="location"`, show the notification with a stop action, stop the service on session end.
- Update gate: the app calls a version endpoint at start; below the minimum version it shows an update screen with the verified download link.

## Verification

- Decompiled release APK contains no secrets or debug flags.
- Cleartext request fails; user CA does not break pinning policy where used.
- Crafted deep link with hostile parameters is rejected without crashes.
- Tracking indicator visible and stops at session end.

## Anti-Patterns & Traps

- Embedding vendor API keys "because it is only an app".
- Trusting a link parameter such as `sessionId` without server verification.
- Certificate pinning without backup pins, bricking the app on rotation.
- Ads SDKs initialized before consent.

## Remediation Prompt

`prompts/remediation/24-android-hardening.md`
