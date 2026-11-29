# Technical Specification: [Feature / Module Name]

> **Specification-Driven Development (SDD) — Technical Specification Phase**  
> **Status**: [Draft / In Review / Approved / Implemented]  
> **Author**: [Author / Agent Profile]  
> **Date**: [YYYY-MM-DD]  
> **Linked Requirements**: [`docs/requirements.md#feature-name`](#)

---

## 1. Executive Summary & Objective

Provide a concise technical overview of the system, module, or feature being specified. State the exact problem solved and architectural intent.

---

## 2. Domain Models & Data Schemas

Define the single source of truth for domain data structures, fields, types, and constraints.

### Entity: `[EntityName]`

```text
Field Name      | Type              | Nullable | Constraints & Validation Rules
----------------|-------------------|----------|----------------------------------------
id              | UUID / String     | No       | Primary Key, UUID v4 format
name            | String            | No       | Length 1..100 characters, trimmed
status          | Enum (StatusType) | No       | One of: DRAFT, ACTIVE, ARCHIVED
created_at      | Timestamp (UTC)   | No       | ISO-8601 UTC timestamp
updated_at      | Timestamp (UTC)   | No       | ISO-8601 UTC timestamp
metadata        | JSON / Map        | Yes      | Max size 64 KB
```

---

## 3. Public Interfaces & API Contracts

### Endpoint / Method: `[e.g., POST /api/v1/resources]`

- **Protocol / Transport**: [REST / gRPC / CLI Command / Internal Service Interface]
- **Authentication / Authorization**: [e.g., Bearer Token with `resource:write` permission]
- **Rate Limit**: [e.g., 60 requests/minute per client IP]

#### Request / Input Schema
```json
{
  "name": "string (1..100 chars, required)",
  "category": "string (enum, required)",
  "attributes": {
    "key": "value"
  }
}
```

#### Response / Output Schema (Success - 200/201)
```json
{
  "data": {
    "id": "uuid-string",
    "name": "string",
    "status": "ACTIVE",
    "created_at": "2026-10-07T12:00:00Z"
  }
}
```

#### Response / Output Schema (Error - 4xx / 5xx)
```json
{
  "error": {
    "code": "INVALID_REQUEST_PAYLOAD",
    "message": "Field 'name' must not be empty",
    "details": [
      {
        "field": "name",
        "issue": "String too short (minimum 1 char)"
      }
    ]
  }
}
```

---

## 4. State Machines & Lifecycle Transitions

Map allowable states and valid transition triggers:

```mermaid
stateDiagram-v2
    [*] --> Draft : Create
    Draft --> Active : Validate & Publish
    Active --> Suspended : Manual Pause / Flag
    Suspended --> Active : Resume
    Active --> Archived : Deprecate / Archive
    Archived --> [*]
```

| From State | Event / Trigger | Guard / Precondition | To State | Side Effects |
|---|---|---|---|---|
| `Draft` | `PUBLISH` | Must have validated fields | `Active` | Emit `ResourcePublished` event |
| `Active` | `PAUSE` | Actor has admin permissions | `Suspended` | Halt active queue jobs |
| `Suspended`| `RESUME` | System health check OK | `Active` | Resume processing |
| `Active` | `ARCHIVE` | No pending transactions | `Archived` | Flush cached records |

---

## 5. Error Taxonomy & Failure Semantics

| Error Code | HTTP / Exit Code | Description & Trigger Cause | Retry Policy |
|---|---|---|---|
| `RESOURCE_NOT_FOUND` | 404 / 1 | The requested resource ID does not exist | No retry |
| `VALIDATION_FAILED` | 400 / 2 | Input violates schema bounds or regex | No retry |
| `UNAUTHORIZED` | 401 / 3 | Missing, expired, or malformed authentication token | Refresh token, then retry |
| `FORBIDDEN` | 403 / 4 | Caller lacks required permissions | No retry |
| `RATE_LIMITED` | 429 / 5 | Request volume exceeds per-minute quota | Retry after `Retry-After` seconds |
| `UPSTREAM_TIMEOUT` | 504 / 6 | Downstream service failed to answer within SLA | Exponential backoff (max 3 retries) |

---

## 6. Non-Negotiable Invariants & Guardrails

- **Invariant 1**: [e.g., Domain calculation must use deterministic fixed-point arithmetic for currency.]
- **Invariant 2**: [e.g., Database transactions must be used for multi-row writes with tenant scoping.]
- **Invariant 3**: [e.g., Sensitive payload fields (tokens, passwords) must never be logged in plaintext.]
