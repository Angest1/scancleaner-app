import { scanLines } from './helpers.mjs';

const ANDROID_MANIFEST_RE = /(?:^|\/)AndroidManifest\.xml$/i;

export const rules = [
  {
    id: 'mob-android-no-cleartext',
    domain: 'mobile-desktop',
    severity: 'error',
    source: '.agents/skills/android-hardening/SKILL.md',
    check(ctx) {
      if (!ANDROID_MANIFEST_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /android:usesCleartextTraffic\s*=\s*["']true["']/i, {
        id: 'mob-android-no-cleartext',
        severity: 'error',
        source: '.agents/skills/android-hardening/SKILL.md',
        message: 'AndroidManifest enables cleartext HTTP traffic (usesCleartextTraffic="true").',
        fix: 'Set android:usesCleartextTraffic="false" and enforce HTTPS via network_security_config.xml.',
      });
    },
  },
  {
    id: 'mob-android-no-debuggable',
    domain: 'mobile-desktop',
    severity: 'error',
    source: '.agents/skills/android-hardening/SKILL.md',
    check(ctx) {
      if (!ANDROID_MANIFEST_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /android:debuggable\s*=\s*["']true["']/i, {
        id: 'mob-android-no-debuggable',
        severity: 'error',
        source: '.agents/skills/android-hardening/SKILL.md',
        message: 'AndroidManifest hardcodes android:debuggable="true".',
        fix: 'Remove android:debuggable from the manifest and let Gradle buildTypes control it.',
      });
    },
  },
  {
    id: 'mob-android-no-allow-backup',
    domain: 'mobile-desktop',
    severity: 'warn',
    source: '.agents/skills/android-hardening/SKILL.md',
    check(ctx) {
      if (!ANDROID_MANIFEST_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /android:allowBackup\s*=\s*["']true["']/i, {
        id: 'mob-android-no-allow-backup',
        severity: 'warn',
        source: '.agents/skills/android-hardening/SKILL.md',
        message: 'AndroidManifest enables android:allowBackup="true" exposing local app data.',
        fix: 'Set android:allowBackup="false" or configure explicit dataExtractionRules.',
      });
    },
  },
  {
    id: 'dsk-electron-no-node-integration',
    domain: 'mobile-desktop',
    severity: 'error',
    source: '.agents/skills/desktop-app-hardening/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /\bnodeIntegration\s*:\s*true\b|\bcontextIsolation\s*:\s*false\b/, {
        id: 'dsk-electron-no-node-integration',
        severity: 'error',
        source: '.agents/skills/desktop-app-hardening/SKILL.md',
        message: 'Insecure Electron webPreferences (nodeIntegration: true or contextIsolation: false).',
        fix: 'Keep nodeIntegration: false and contextIsolation: true with a minimal contextBridge preload.',
      });
    },
  },
  {
    id: 'dsk-electron-no-disabled-security',
    domain: 'mobile-desktop',
    severity: 'error',
    source: '.agents/skills/desktop-app-hardening/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /\bwebSecurity\s*:\s*false\b|\bsandbox\s*:\s*false\b|\ballowRunningInsecureContent\s*:\s*true\b/,
        {
          id: 'dsk-electron-no-disabled-security',
          severity: 'error',
          source: '.agents/skills/desktop-app-hardening/SKILL.md',
          message: 'Electron security control disabled (webSecurity, sandbox, or allowRunningInsecureContent).',
          fix: 'Keep webSecurity: true, sandbox: true, and allowRunningInsecureContent: false.',
        },
      );
    },
  },
  {
    id: 'dsk-ipc-no-wildcard-bind',
    domain: 'mobile-desktop',
    severity: 'error',
    source: '.agents/skills/local-privilege-ipc/SKILL.md',
    check(ctx) {
      if (!/ipc|pipe|daemon|helper|service/i.test(ctx.relPath)) return [];
      return scanLines(ctx, /\blisten\s*\([^)]*['"]0\.0\.0\.0['"]|host\s*[:=]\s*['"]0\.0\.0\.0['"]/, {
        id: 'dsk-ipc-no-wildcard-bind',
        severity: 'error',
        source: '.agents/skills/local-privilege-ipc/SKILL.md',
        message: 'Local privileged IPC/helper server binds to 0.0.0.0 instead of loopback.',
        fix: 'Bind strictly to 127.0.0.1 / named pipe / Unix socket with peer authentication.',
      });
    },
  },
];
