# Standards Alignment Map

An aid for audits and customer questionnaires. It shows which published frameworks the controls of `test-integrity` and `test-evidence` correspond to. It is not a certification claim: conformance to a standard is assessed against the standard itself, in your context, by qualified people. Confirm the current edition of each standard before citing it.

| Control(s) | Reference | How it relates |
|---|---|---|
| TST-01.1, TST-01.2, TST-01.12 | ISTQB glossary and syllabus (test basis, test oracle, test case); ISO/IEC/IEEE 29119-1 (concepts) | A test needs a test basis and an independent oracle; names and expected results derive from the basis |
| TST-01.13, TST-01.14, TST-02.7 | Mutation testing research; the Google ICSE-SEIP 2018 paper on mutation testing at Google; property-based testing literature | Mutation score measures whether tests detect faults; considered the strongest test-adequacy criterion |
| TST-02.1 | ISO/IEC/IEEE 29119-3 (test documentation); ISO/IEC 27001:2022 Annex A 8.29; IEEE 829 (superseded by 29119-3) | Traceability from requirements to test cases is a documented expectation and a common audit request |
| TST-02.2 | ISO/IEC/IEEE 29119-2 (test processes) and 29119-4 (test techniques); ISTQB test techniques | Planned test design with recognized techniques and entry and exit criteria |
| TST-02.3, TST-02.4, TST-02.5, TST-02.15, TST-02.16 | SOC 2 Trust Services Criteria CC8.1 (change management); ISO/IEC 27001:2022 Annex A 8.29 (acceptance testing); NIST SP 800-218 SSDF (test executable code) | Changes are tested and approved before release, with retained evidence and criteria |
| TST-02.12 | OWASP ASVS (verification requirements); OWASP Web Security Testing Guide; ISO/IEC 27001:2022 Annex A 8.29 | Security test cases derived from security requirements; results kept as acceptance evidence |
| TST-02.6, TST-02.7 | Google Testing Blog, "Code Coverage Best Practices" (60 percent acceptable, 75 commendable, 90 exemplary; no single mandate); NISTIR 8397 (developer verification of code) | Coverage as one signal with team-chosen targets; verification beyond coverage |
| TST-02.11 | ISO/IEC 25010 product quality model; the test pyramid and contract-testing practice | Quality characteristics drive which test levels and non-functional tests exist |
| Regulated domains | DO-178C (airborne software, structural coverage including MC/DC), IEC 62304 (medical device software), ISO 26262 (road vehicles) | Domain standards impose stricter coverage and independence rules; use them instead of this map where they apply |

Practices without a formal standard behind them (flaky registries, retry accounting, quarantine jobs, mutation break thresholds) are industry practice; the thresholds are team policy.
