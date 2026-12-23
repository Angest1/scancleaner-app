import { scanLines } from './helpers.mjs';

const COMPOSE_RE = /(?:^|\/)(?:docker-)?compose[^/]*\.ya?ml$/i;
const DOCKERFILE_RE = /(?:^|\/)Dockerfile(?:\.[^/]+)?$|\.dockerfile$/i;
const CI_RE = /\.github\/workflows\/[^/]+\.ya?ml$/i;
const SHELL_RE = /\.(?:sh|ps1)$/i;

export const rules = [
  {
    id: 'ops-compose-no-container-name',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/containerize-shared-host/SKILL.md',
    check(ctx) {
      if (!COMPOSE_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /^\s*container_name\s*:/, {
        id: 'ops-compose-no-container-name',
        severity: 'error',
        source: '.agents/skills/containerize-shared-host/SKILL.md',
        message: 'Hardcoded container_name collides across projects on a shared host.',
        fix: 'Remove container_name and rely on the top-level Compose project name.',
      });
    },
  },
  {
    id: 'ops-compose-require-project-name',
    domain: 'ops-devops',
    severity: 'warn',
    source: '.agents/skills/containerize-shared-host/SKILL.md',
    check(ctx) {
      if (!COMPOSE_RE.test(ctx.relPath)) return [];
      if (/^name\s*:/m.test(ctx.content)) return [];
      return [
        {
          ruleId: 'ops-compose-require-project-name',
          line: 1,
          severity: 'warn',
          source: '.agents/skills/containerize-shared-host/SKILL.md',
          message: 'Compose file lacks a top-level name: declaration.',
          fix: 'Add a unique top-level name: <project-slug> to prevent directory-based collisions.',
        },
      ];
    },
  },
  {
    id: 'ops-compose-no-docker-sock',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/container-vps-hardening/SKILL.md',
    check(ctx) {
      if (!COMPOSE_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /\/var\/run\/docker\.sock\b/, {
        id: 'ops-compose-no-docker-sock',
        severity: 'error',
        source: '.agents/skills/container-vps-hardening/SKILL.md',
        message: 'Direct /var/run/docker.sock mount grants root-equivalent host access.',
        fix: 'Remove the socket mount or route read-only operations through a restricted socket proxy.',
      });
    },
  },
  {
    id: 'ops-compose-no-privileged-or-host',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/container-vps-hardening/SKILL.md',
    check(ctx) {
      if (!COMPOSE_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /^\s*(?:privileged\s*:\s*true|network_mode\s*:\s*['"]?host['"]?)\b/, {
        id: 'ops-compose-no-privileged-or-host',
        severity: 'error',
        source: '.agents/skills/container-vps-hardening/SKILL.md',
        message: 'Container runs with privileged: true or network_mode: host.',
        fix: 'Drop privileges, use a dedicated bridge network, and grant only minimal capabilities.',
      });
    },
  },
  {
    id: 'ops-docker-no-latest-tag',
    domain: 'ops-devops',
    severity: 'warn',
    source: '.agents/skills/container-vps-hardening/SKILL.md',
    check(ctx) {
      if (!COMPOSE_RE.test(ctx.relPath) && !DOCKERFILE_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /(?:^\s*FROM\s+\S+:latest\b|^\s*image\s*:\s*\S+:latest\b)/i, {
        id: 'ops-docker-no-latest-tag',
        severity: 'warn',
        source: '.agents/skills/container-vps-hardening/SKILL.md',
        message: 'Unpinned :latest Docker image tag makes builds non-reproducible.',
        fix: 'Pin an explicit version tag or immutable SHA-256 digest.',
      });
    },
  },
  {
    id: 'ops-dockerfile-no-secret-env',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/key-hygiene/SKILL.md',
    check(ctx) {
      if (!DOCKERFILE_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /^\s*(?:ENV|ARG)\s+[A-Z0-9_]*(?:SECRET|PASSWORD|TOKEN|API_KEY|PRIVATE)[A-Z0-9_]*\s*=/i, {
        id: 'ops-dockerfile-no-secret-env',
        severity: 'error',
        source: '.agents/skills/key-hygiene/SKILL.md',
        message: 'Secret or token baked into Dockerfile ENV/ARG layer.',
        fix: 'Inject secrets at runtime via environment/secrets store or BuildKit --mount=type=secret.',
      });
    },
  },
  {
    id: 'ops-dockerignore-env',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/container-vps-hardening/SKILL.md',
    check(ctx) {
      if (!/(?:^|\/)\.dockerignore$/.test(ctx.relPath)) return [];
      if (/^\.env(?:\b|\*|\.)/m.test(ctx.content)) return [];
      return [
        {
          ruleId: 'ops-dockerignore-env',
          line: 1,
          severity: 'error',
          source: '.agents/skills/container-vps-hardening/SKILL.md',
          message: '.dockerignore does not exclude .env files from build context.',
          fix: 'Add .env and .env.* to .dockerignore.',
        },
      ];
    },
  },
  {
    id: 'ops-ci-no-masked-test-failure',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/test-evidence/SKILL.md',
    check(ctx) {
      if (!CI_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /continue-on-error\s*:\s*true|(?:npm|pnpm|yarn|jest|vitest|pytest|phpunit|go test|cargo test|node\s+\S*test)[^#\r\n]*\|\|\s*(?:true|exit\s+0|:)/,
        {
          id: 'ops-ci-no-masked-test-failure',
          severity: 'error',
          source: '.agents/skills/test-evidence/SKILL.md',
          message: 'CI workflow masks test or gate failures (continue-on-error / || true).',
          fix: 'Let failing test and verification steps fail the pipeline.',
        },
      );
    },
  },
  {
    id: 'ops-no-unsafe-rm-rf',
    domain: 'ops-devops',
    severity: 'error',
    source: '.agents/skills/destructive-operations/SKILL.md',
    check(ctx) {
      if (!SHELL_RE.test(ctx.relPath) && !CI_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /\brm\s+-[a-z]*r[a-z]*f[a-z]*\s+(?:\/(?:\s|$|\*)|\$[A-Za-z_][A-Za-z0-9_]*\/?)/, {
        id: 'ops-no-unsafe-rm-rf',
        severity: 'error',
        source: '.agents/skills/destructive-operations/SKILL.md',
        message: 'Destructive rm -rf targets root or an unquoted shell variable.',
        fix: 'Canonicalize and validate paths against a denylist, and quote variables with "${VAR:?}".',
      });
    },
  },
];
