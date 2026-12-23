import { scanLines } from './helpers.mjs';

export const rules = [
  {
    id: 'int-no-unofficial-whatsapp',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/whatsapp-messaging/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /\b(?:whatsapp-web\.js|@whiskeysockets\/baileys|baileys|venom-bot|wppconnect|yowsup)\b/i,
        {
          id: 'int-no-unofficial-whatsapp',
          severity: 'error',
          source: '.agents/skills/whatsapp-messaging/SKILL.md',
          message: 'Unofficial WhatsApp client/scraping library violates Meta platform terms.',
          fix: 'Use the official WhatsApp Business Platform (Cloud API).',
        },
      );
    },
  },
  {
    id: 'int-meta-embedded-signup-origin',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/whatsapp-embedded-signup/SKILL.md',
    check(ctx) {
      if (!/\bWA_EMBEDDED_SIGNUP\b/.test(ctx.content)) return [];
      if (/\b[A-Za-z_$][A-Za-z0-9_$]*\.origin\b/.test(ctx.content)) return [];
      return scanLines(
        ctx,
        /\bWA_EMBEDDED_SIGNUP\b/,
        {
          id: 'int-meta-embedded-signup-origin',
          severity: 'error',
          source: '.agents/skills/whatsapp-embedded-signup/SKILL.md',
          message: 'WA_EMBEDDED_SIGNUP postMessage handler lacks event.origin validation.',
          fix: 'Verify event.origin === "https://www.facebook.com" (or Meta allowlist) before trusting the event.',
        },
        { once: true },
      );
    },
  },
  {
    id: 'int-meta-no-secret-in-fblogin',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/whatsapp-embedded-signup/SKILL.md',
    check(ctx) {
      if (!/\bFB\.login\s*\(/.test(ctx.content)) return [];
      return scanLines(ctx, /\b(?:app_secret|client_secret|APP_SECRET|META_SECRET)\b/, {
        id: 'int-meta-no-secret-in-fblogin',
        severity: 'error',
        source: '.agents/skills/whatsapp-embedded-signup/SKILL.md',
        message: 'Meta app/client secret referenced in client file executing FB.login.',
        fix: 'Exchange authorization codes strictly on the backend server.',
      });
    },
  },
  {
    id: 'int-ai-no-dangerously-allow-browser',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/ai-providers/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /\bdangerouslyAllowBrowser\s*:\s*true\b/, {
        id: 'int-ai-no-dangerously-allow-browser',
        severity: 'error',
        source: '.agents/skills/ai-providers/SKILL.md',
        message: 'dangerouslyAllowBrowser: true exposes LLM provider API keys in client code.',
        fix: 'Proxy all LLM provider calls through a server-side endpoint.',
      });
    },
  },
  {
    id: 'int-ai-no-floating-latest-model',
    domain: 'integrations',
    severity: 'warn',
    source: '.agents/skills/ai-providers/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /\bmodel\b["']?\s*[:=]\s*["'][a-z0-9._:-]+(?:-latest|:latest)["']/i, {
        id: 'int-ai-no-floating-latest-model',
        severity: 'warn',
        source: '.agents/skills/ai-providers/SKILL.md',
        message: 'Floating LLM model alias (-latest / :latest) can silently change behavior.',
        fix: 'Pin an explicit dated/versioned model ID in a single configuration constant.',
      });
    },
  },
  {
    id: 'int-ai-no-prompt-injection-interp',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/ai-chatbots/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /(?:system(?:_prompt|Prompt|_message)?|SYSTEM_PROMPT|role["']?\s*:\s*["']system["'])[^\r\n]*(?:\$\{[^}]*(?:req|user|input|message|body|query)[^}]*\}|\+\s*(?:req|user|input|message|body)\b)/,
        {
          id: 'int-ai-no-prompt-injection-interp',
          severity: 'error',
          source: '.agents/skills/ai-chatbots/SKILL.md',
          message: 'Untrusted user input interpolated directly into a system prompt.',
          fix: 'Keep system instructions static and pass user input strictly in the user role message.',
        },
      );
    },
  },
  {
    id: 'int-ai-no-tool-shell-exec',
    domain: 'integrations',
    severity: 'error',
    source: '.agents/skills/ai-chatbots/SKILL.md',
    check(ctx) {
      if (!/\b(?:tool_calls|function_call|functionDeclarations)\b/.test(ctx.content)) return [];
      return scanLines(ctx, /\b(?:eval|exec|execSync|child_process|subprocess|os\.system|shell_exec)\b/, {
        id: 'int-ai-no-tool-shell-exec',
        severity: 'error',
        source: '.agents/skills/ai-chatbots/SKILL.md',
        message: 'LLM tool-calling module combines model tool dispatch with eval/shell execution.',
        fix: 'Restrict tools to least-privilege, schema-validated allowlisted actions without arbitrary execution.',
      });
    },
  },
];
