---
id: TASK-212
title: Evaluate Rustls Cryptography Provider
status: pending
category: repo-process
related_features:
  - SPEC-003
owner: albertattard
created: 2026-12-15
updated: 2026-12-15
---

## Summary

Evaluate replacing the deprecated rustls ring provider, which does not support
post-quantum key exchange. The temporary scoped deprecation allowance retains
the Linux compiler compatibility that motivated the ring selection in #37.

## Acceptance Criteria

- [ ] Compare maintained provider options, their TLS interoperability and
      post-quantum support, and record a decision.
- [ ] Verify builds for the supported Linux musl and macOS ARM release targets,
      and investigate the older Linux compiler environments affected by #37.
- [ ] Verify HTTPS certificate validation and interoperability with the chosen
      provider; assess any user-visible change against the relevant spec.
- [ ] Remove the temporary allowance if a suitable replacement is adopted, or
      document the remaining constraint and revisit plan.
