# ADR-[NNNN]: [Short Title of Architectural Decision]

> **Architecture Decision Record (ADR)**  
> **Status**: [Proposed / Accepted / Superseded / Deprecated / Rejected]  
> **Deciders**: [List of participants / stakeholders / agents]  
> **Date**: [YYYY-MM-DD]  
> **Technical Story**: [Link to issue, requirement, or ticket]

---

## 1. Context & Problem Statement

Describe the context and problem that brought about the need for this architectural decision. Explain the forces at play (e.g., technical limitations, performance requirements, security compliance, team workflow).

---

## 2. Decision Drivers

* **Driver 1**: [e.g., Need for sub-50ms response times under high concurrency]
* **Driver 2**: [e.g., Strict multi-tenant data isolation required by regulatory standards]
* **Driver 3**: [e.g., Developer velocity and maintainability without framework lock-in]

---

## 3. Considered Options

* **Option 1**: [Description of Option 1]
* **Option 2**: [Description of Option 2]
* **Option 3**: [Description of Option 3]

---

## 4. Decision Outcome

**Chosen Option**: **[Option X]**, because [concise rationale summarizing key advantages and alignment with drivers].

### Positive Consequences (Pros)
* [Benefit 1, e.g., Eliminates N+1 database queries through batching]
* [Benefit 2, e.g., Enables fully isolated in-memory unit testing]
* [Benefit 3, e.g., Native language compile-time type safety]

### Negative Consequences (Cons / Trade-offs)
* [Trade-off 1, e.g., Introduces additional layer of repository interfaces]
* [Trade-off 2, e.g., Requires initial data migration script]

---

## 5. Pros and Cons of the Options

### [Option 1]
* **Good, because**: [Advantage]
* **Bad, because**: [Disadvantage]

### [Option 2]
* **Good, because**: [Advantage]
* **Bad, because**: [Disadvantage]

### [Option 3]
* **Good, because**: [Advantage]
* **Bad, because**: [Disadvantage]

---

## 6. Implementation & Operational Invariants

* **Invariant 1**: [Specific structural rule enforced as a consequence of this decision]
* **Invariant 2**: [Anti-pattern strictly forbidden under this decision]
