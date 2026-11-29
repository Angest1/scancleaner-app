---
name: security-review
description: Conduct threat modeling, trust boundary analysis, input boundary audits, authentication/authorization checks, and secure coding invariant verification. Read before touching auth, permissions, secrets, or public endpoints.
---

# Security Audit & Threat Modeling Skill

## Purpose & Scope

Systematically analyze, identify, and mitigate security vulnerabilities across codebases. This skill establishes threat modeling practices, trust boundary verification, defense-in-depth principles, and a reusable checklist of secure coding invariants to keep systems secure by design.

## When to Use

- When authoring or modifying authentication, authorization, or session management logic.
- When creating or changing public API endpoints, webhooks, or file upload handlers.
- When handling secrets, API tokens, cryptographic primitives, or database credentials.
- When performing security reviews prior to production releases.

## Preconditions & Inputs

- Architecture topology and data flow diagrams (from `.agents/skills/architecture`).
- Technical specifications and API contract definitions (from `.agents/skills/specification`).
- Project dependencies and container configurations.

## Discovery Phase

1. **Map Trust Boundaries**: Identify where untrusted external data crosses into the trusted internal system:
   * Anonymous Internet Clients → Public API Gateway / Web Layer.
   * Authenticated Users → Tenant Scoped Application Services.
   * Third-Party Webhooks (e.g., Stripe, PayPal, GitHub) → Ingestion Handlers.
   * Application → Internal Databases, Caches, and Message Queues.
2. **Catalog Sensitive Assets**: Identify what requires protection: user credentials, PII (Personally Identifiable Information), financial data, API keys, intellectual property, system availability.

## Workflow & Method

```mermaid
flowchart TD
    A["Map Trust Boundaries & Threat Actors"] --> B["Apply STRIDE Threat Modeling"]
    B --> C["Audit Input Validation & Boundary Bounds"]
    C --> D["Verify Authentication, Sessions & Token Lifecycle"]
    D --> E["Verify Authorization, RBAC & Tenant Scoping"]
    E --> F["Audit Secrets, Cryptography & Data Protection"]
    F --> G["Check Error Handling & Information Leakage"]
    G --> H["Author Security Regression Test for every Fix"]
```

1. **Apply STRIDE Threat Modeling**:
   * **S**poofing: Can an attacker impersonate another user or service?
   * **T**ampering: Can an attacker modify data in transit or at rest without detection?
   * **R**epudiation: Can actions occur without attributable audit logging?
   * **I**nformation Disclosure: Does the system leak secrets, stack traces, or other users' data?
   * **D**enial of Service: Can resource exhaustion (memory, CPU, disk, rate limits) crash the system?
   * **E**levation of Privilege: Can an unprivileged user execute administrative actions?
2. **Enforce Core Security Invariants**:
   * **Fail-Closed Principle**: If authentication, token parsing, or permission evaluation fails, deny access immediately.
   * **Input Boundaries**: Every string must have a maximum length bound, every array a length cap, and every numeric parameter a range check.
   * **Typed, Revocable Tokens**: Tokens must have explicit types, expiration timestamps, and revocation mechanisms. Sensitive tokens must never be accessible via client-side scripts.
   * **Multi-Layer Authorization**: Enforce authorization at the route guard, at the application service, and at the database query layer (scoping queries by tenant/user id).
   * **Atomic Counter Protection**: Implement brute-force protection (login attempts, OTP submissions) using atomic database/cache operations to prevent race conditions.
   * **Safe Cryptography**: Use industry-standard, audited hashing algorithms (e.g., Argon2id, bcrypt, scrypt for passwords; HMAC-SHA256 for signatures; constant-time comparisons for tokens).
   * **Injection Prevention**: Use parameterized queries exclusively for databases; sanitize and context-escape data rendered into HTML, shell commands, or logs.
   * **Webhook Verification**: Always verify cryptographic signatures on incoming webhooks before processing payloads.
3. **Mandatory Security Regression Test**:
   * Every security vulnerability identified and fixed **must** include an automated regression test demonstrating that the exploit attempt is properly rejected.

## Outputs & Artifacts

- **Security Audit Summary**: Document of identified threats, severities, and mitigations.
- **Automated Security Regression Tests**: Test cases verifying rejection of malicious or unauthorized requests.

## Safe Actions & Guardrails

- **Never Commit Secrets**: Do not store real API keys, passwords, private certificates, or production tokens in git.
- **Never Log Sensitive Payloads**: Redact passwords, tokens, cookies, and credit card numbers from logs.
- **Do Not Roll Custom Crypto**: Always rely on standard, peer-reviewed cryptographic libraries.

## Validation & Verification

- Run security test suites and automated vulnerability scanners.
- Manually trace request paths from public entry points through to database queries to ensure tenant and authorization filters cannot be bypassed.

## Failure Handling & Rollback

- If a high/critical security vulnerability is found: immediately isolate the vulnerable endpoint, disable the vulnerable path or apply a hotfix, and publish an advisory.

## Success Criteria

- All trust boundaries identified and protected with authentication and rate limiting.
- Multi-layer authorization enforced on all protected resources.
- Zero secrets committed in code or logs.
- Automated tests prove unauthorized access is blocked.

## Anti-Patterns & Traps

- **Client-Side Security**: Relying on frontend validation or UI hiding for access control.
- **Insecure Direct Object References (IDOR)**: Using IDs directly from request parameters without verifying ownership.
- **Leaking Stack Traces**: Returning raw database errors or framework exceptions to external clients.
- **Timing Attacks**: Comparing security tokens using standard `==` instead of constant-time string comparisons.

## Lightweight Variant

For simple endpoint additions:
- Verify: Rate limit present, input schema bounded, authorization guard attached, query scoped by user/tenant id, tests assert 401/403 on unauthorized access.
