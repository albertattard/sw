# Tasks

File-based task tracker for Sociable Weaver.

## Task Metadata

New task files must include these front matter fields:

- `id`
- `title`
- `status`
- `category`
- `related_features`
- `owner`
- `created`
- `updated`

## Task Directories

- New task files live under `docs/tasks/<category>/`.
- Task filenames stay unchanged when tasks are moved into category directories.
- [README.md](./README.md) remains the root entry point and master index for all task files.

## Task Categories

Use one of these controlled `category` values for new tasks:

- `discovery`
- `validate`
- `format`
- `run`
- `rewrite`
- `prerequisite`
- `display-file`
- `example`
- `explain`
- `init`
- `import`
- `release`
- `repo-process`

These categories group tasks by feature or workstream without changing the
task history. Existing task files may be backfilled incrementally into
category-specific directories.

Expected task directories:

- `docs/tasks/discovery/`
- `docs/tasks/validate/`
- `docs/tasks/format/`
- `docs/tasks/run/`
- `docs/tasks/rewrite/`
- `docs/tasks/prerequisite/`
- `docs/tasks/display-file/`
- `docs/tasks/example/`
- `docs/tasks/explain/`
- `docs/tasks/init/`
- `docs/tasks/import/`
- `docs/tasks/release/`
- `docs/tasks/repo-process/`

## Pending

- [ ] [TASK-212: Evaluate Rustls Cryptography Provider](repo-process/TASK-212-evaluate-rustls-cryptography-provider.md)
- [ ] [TASK-199: Evaluate AI Agent Use Of SW](discovery/TASK-199-evaluate-ai-agent-use-of-sw.md)
- [ ] [TASK-158: Publish And Validate Official Release Distribution](release/TASK-158-publish-first-official-release.md)
- [ ] [TASK-121: Support Command Preconditions And Port Checks](run/TASK-121-support-command-preconditions-and-port-checks.md)

## In Progress

- (none)

## Done

- [x] [TASK-211: Show Command Environment Bindings In Examples](example/TASK-211-show-command-environment-bindings.md)
- [x] [TASK-182: Publish Homebrew Tap Formula](release/TASK-182-publish-homebrew-tap-formula.md)
- [x] [TASK-210: Recognize JSON DisplayFile Fences](display-file/TASK-210-recognize-json-display-file-fences.md)

- [x] [TASK-205: Add Secrets Example](example/TASK-205-add-secrets-example.md)
- [x] [TASK-208: Replace Unmaintained Chrono Dependency](repo-process/TASK-208-replace-chrono.md)
- [x] [TASK-209: Upgrade Getrandom Dependency](repo-process/TASK-209-upgrade-getrandom.md)
- [x] [TASK-207: Temporarily Except Chrono Maintenance Advisory](repo-process/TASK-207-temporarily-except-chrono-advisory.md)
- [x] [TASK-206: Order Nested Schema Fields During Formatting](format/TASK-206-order-nested-schema-fields.md)
- [x] [TASK-204: Support Generated Run Secrets](run/TASK-204-support-generated-run-secrets.md)
- [x] [TASK-203: Place DisplayFile Content Type After Path](format/TASK-203-place-display-file-content-type-after-path.md)
- [x] [TASK-202: Place Output Before Capture](format/TASK-202-place-output-before-capture.md)
- [x] [TASK-201: Order Fields For All Entry Types](format/TASK-201-order-fields-for-all-entry-types.md)
- [x] [TASK-200: Order Command Fields During Format](format/TASK-200-order-command-fields-during-format.md)
- [x] [TASK-198: Enforce Datetime Anchor Uniqueness At Runtime](rewrite/TASK-198-enforce-datetime-anchor-uniqueness-at-runtime.md)
- [x] [TASK-127: Support Numeric Captures And Markdown Arithmetic](run/TASK-127-support-numeric-captures-and-markdown-arithmetic.md)
- [x] [TASK-197: Support Properties DisplayFile Content Type](display-file/TASK-197-support-properties-display-file-content-type.md)
- [x] [TASK-196: Surface DisplayFile Trim Marker Suppression](example/TASK-196-surface-display-file-trim-marker-suppression.md)
- [x] [TASK-195: Complete DisplayFile Example Discovery](example/TASK-195-complete-display-file-example-discovery.md)
- [x] [TASK-194: Publish Homebrew-Synchronized v0.1.3 Release](release/TASK-194-publish-homebrew-synchronized-v0-1-3-release.md)
- [x] [TASK-193: Add One Flow Release Trigger](repo-process/TASK-193-add-one-flow-release-trigger.md)
- [x] [TASK-192: Link Agent Git Guidance To Delivery Guide](repo-process/TASK-192-link-agent-git-guidance-to-delivery-guide.md)
- [x] [TASK-191: Consolidate Change Delivery Guide](repo-process/TASK-191-consolidate-change-delivery-guide.md)
- [x] [TASK-190: Mark Start Line Display Excerpts](display-file/TASK-190-mark-start-line-display-excerpts.md)
- [x] [TASK-189: Mark Truncated Display Excerpts](display-file/TASK-189-mark-truncated-display-excerpts.md)
- [x] [TASK-188: Publish Homebrew-Synchronized v0.1.2 Release](release/TASK-188-publish-homebrew-synchronized-v0-1-2-release.md)
- [x] [TASK-187: Default Display Line Count To First Line](display-file/TASK-187-default-display-line-count-to-first-line.md)
- [x] [TASK-186: Publish Homebrew-Synchronized v0.1.1 Release](release/TASK-186-publish-homebrew-synchronized-v0-1-1-release.md)
- [x] [TASK-185: Synchronize Homebrew Tap On Release](release/TASK-185-synchronize-homebrew-tap-on-release.md)
- [x] [TASK-184: Allow Safe Command Output Fence Labels](run/TASK-184-allow-safe-command-output-fence-labels.md)
- [x] [TASK-183: Accept Numeric Java Prerequisite Versions](prerequisite/TASK-183-accept-numeric-java-prerequisite-versions.md)
- [x] [TASK-181: Publish Apple Silicon And Portable Linux Release Archives](release/TASK-181-publish-apple-silicon-and-portable-linux-archives.md)
- [x] [TASK-180: Add Runbook Execution Consent Guidance](explain/TASK-180-add-runbook-execution-consent-guidance.md)
- [x] [TASK-179: Add Generated Skill Write Safety Guidance](explain/TASK-179-add-generated-skill-write-safety-guidance.md)
- [x] [TASK-178: Remove Repository Process Rule From Skill](explain/TASK-178-remove-repository-process-rule-from-skill.md)
- [x] [TASK-177: Describe Tested Documentation Purpose In Skill](explain/TASK-177-describe-tested-documentation-purpose-in-skill.md)
- [x] [TASK-176: Link Runbook Entry Guide From Skill](explain/TASK-176-link-runbook-entry-guide-from-skill.md)
- [x] [TASK-175: Use Targeted Skill Discovery](explain/TASK-175-use-targeted-skill-discovery.md)
- [x] [TASK-174: Recognize YAML DisplayFile Fences](display-file/TASK-174-recognize-yaml-display-file-fences.md)
- [x] [TASK-173: Recognize Shell DisplayFile Fences](display-file/TASK-173-recognize-shell-display-file-fences.md)
- [x] [TASK-172: Avoid Duplicate Feature Branch CI](repo-process/TASK-172-avoid-duplicate-feature-branch-ci.md)
- [x] [TASK-171: Support ChangeDirectory Entry](run/TASK-171-support-change-directory-entry.md)
- [x] [TASK-170: Preserve Custom Datetime Shift Offsets](rewrite/TASK-170-preserve-custom-datetime-shift-offsets.md)
- [x] [TASK-169: Support Command Execute When OS](run/TASK-169-support-command-execute-when-os.md)
- [x] [TASK-168: Support Lowercase Dockerfile Fence Label](display-file/TASK-168-support-lowercase-dockerfile-fence-label.md)
- [x] [TASK-167: Surface DisplayFile Offset In Example Output](example/TASK-167-surface-display-file-offset-in-example.md)
- [x] [TASK-166: Suggest Resume Command After Run Failure](run/TASK-166-suggest-resume-command-after-run-failure.md)
- [x] [TASK-165: Rebuild Local Binary After Merge Cleanup](repo-process/TASK-165-rebuild-local-binary-after-merge-cleanup.md)
- [x] [TASK-164: Start Runbook At Entry](run/TASK-164-start-runbook-at-entry.md)
- [x] [TASK-163: Preserve Run State On Failure](run/TASK-163-preserve-run-state-on-failure.md)
- [x] [TASK-162: Preserve Scalar Prose Blocks During Format](format/TASK-162-preserve-scalar-prose-blocks-during-format.md)
- [x] [TASK-161: Support Dockerfile DisplayFile Content Type](display-file/TASK-161-support-dockerfile-display-file-content-type.md)
- [x] [TASK-160: Support DisplayUrl Entries](display-file/TASK-160-support-display-url-entries.md)
- [x] [TASK-159: Include Failing Command Entry in Assertion Errors](run/TASK-159-include-failing-command-entry-in-assertion-errors.md)
- [x] [TASK-157: Support Java EPP Prerequisites](prerequisite/TASK-157-support-java-epp-prerequisites.md)
- [x] [TASK-156: Support Markdown Command Output Content Type](run/TASK-156-support-markdown-command-output-content-type.md)
- [x] [TASK-155: Support DisplayFile Content Type](display-file/TASK-155-support-display-file-content-type.md)
- [x] [TASK-149: Recognize Markdown DisplayFile Fences](display-file/TASK-149-recognize-markdown-display-file-fences.md)
- [x] [TASK-148: Support CLI Working Directory](run/TASK-148-support-cli-working-directory.md)
- [x] [TASK-147: Adopt Working Directory Runbook Field](run/TASK-147-adopt-working-directory-runbook-field.md)
- [x] [TASK-147: Support Literal At Before Capture Interpolation](run/TASK-147-support-literal-at-before-capture-interpolation.md)
- [x] [TASK-146: Support Stderr Command Captures](run/TASK-146-support-stderr-command-captures.md)
- [x] [TASK-145: Support Regex Keep Between Boundaries](rewrite/TASK-145-support-regex-keep-between-boundaries.md)
- [x] [TASK-144: Support Output Options On Implicit Run](run/TASK-144-support-output-options-on-implicit-run.md)
- [x] [TASK-143: Preserve Cleanup Line Continuations](run/TASK-143-preserve-cleanup-line-continuations.md)
- [x] [TASK-142: Improve Cleanup Failure Diagnostics](run/TASK-142-improve-cleanup-failure-diagnostics.md)
- [x] [TASK-141: Upgrade Rust Toolchain To 1.95](repo-process/TASK-141-upgrade-rust-toolchain-to-1-95.md)
- [x] [TASK-139: Support Breakpoint Entry](run/TASK-139-support-breakpoint-entry.md)
- [x] [TASK-140: Report Total Verbose Run Time](run/TASK-140-report-total-verbose-run-time.md)
- [x] [TASK-138: Avoid Premature Generated Fence Closures](run/TASK-138-avoid-premature-generated-fence-closures.md)
- [x] [TASK-137: Expand Skill Export Operating Guide](explain/TASK-137-expand-skill-export-operating-guide.md)
- [x] [TASK-136: Use Block Scalar Markdown In Init Sample](init/TASK-136-use-block-scalar-markdown-in-init-sample.md)
- [x] [TASK-135: Support Caption Capture Interpolation](run/TASK-135-support-caption-capture-interpolation.md)
- [x] [TASK-134: Support Patch Debug Diagnostics](run/TASK-134-support-patch-debug-diagnostics.md)
- [x] [TASK-133: Surface Command Capture Stage Discovery](discovery/TASK-133-surface-command-capture-stage-discovery.md)
- [x] [TASK-132: Support Limit Lines Output Rewrite](rewrite/TASK-132-support-limit-lines-output-rewrite.md)
- [x] [TASK-131: Accept Scalar Patch Text](run/TASK-131-accept-scalar-patch-text.md)
- [x] [TASK-130: Add Runbook Entity Editing Guide](discovery/TASK-130-add-runbook-entity-editing-guide.md)
- [x] [TASK-129: Add Human Guide Documentation Structure](discovery/TASK-129-add-human-guide-documentation-structure.md)
- [x] [TASK-128: Surface Datetime Rewrite Reuse Discovery](discovery/TASK-128-surface-datetime-rewrite-reuse-discovery.md)
- [x] [TASK-126: Surface Command Debug Discovery In Explain And Example](discovery/TASK-126-surface-command-debug-discovery-in-explain-and-example.md)
- [x] [TASK-125: Normalize Scalar-Capable Arrays During JSON To YAML Convert](format/TASK-125-normalize-scalar-capable-arrays-during-json-to-yaml-convert.md)
- [x] [TASK-124: Apply Command Timeout To Full Entry Lifecycle](run/TASK-124-apply-command-timeout-to-full-entry-lifecycle.md)
- [x] [TASK-123: Surface Markdown Capture Interpolation In Help And Explain](discovery/TASK-123-surface-markdown-capture-interpolation-in-help-and-explain.md)
- [x] [TASK-122: Shorten Default Command Timeout](run/TASK-122-shorten-default-command-timeout.md)
- [x] [TASK-120: Link Generated Marker To Project Repository](run/TASK-120-link-generated-marker-to-project-repository.md)
- [x] [TASK-119: Modernize Prerequisite Example Snippet](example/TASK-119-modernize-prerequisite-example-snippet.md)
- [x] [TASK-118: Implement Convert Command](format/TASK-118-implement-convert-command.md)
- [x] [TASK-117: Standardize Indented YAML Sequences](format/TASK-117-standardize-indented-yaml-sequences.md)
- [x] [TASK-116: Add Blank Lines Between Formatted YAML Entries](format/TASK-116-add-blank-lines-between-formatted-yaml-entries.md)
- [x] [TASK-115: Support Markdown Indent](run/TASK-115-support-markdown-indent.md)
- [x] [TASK-059: Implement Format Command](format/TASK-059-implement-format-command.md)
- [x] [TASK-114: Clarify Format Defaults By Workflow](discovery/TASK-114-clarify-format-defaults-by-workflow.md)
- [x] [TASK-113: Default Init Output To YAML](init/TASK-113-default-init-output-to-yaml.md)
- [x] [TASK-028: Implement Init Command](init/TASK-028-implement-init-command.md)
- [x] [TASK-112: Surface Cleanup Discovery In Help And Explain](discovery/TASK-112-surface-cleanup-discovery-in-help-and-explain.md)
- [x] [TASK-111: Reject Ambiguous Default Runbook Selection](discovery/TASK-111-reject-ambiguous-default-runbook-selection.md)
- [x] [TASK-110: Render Working Dir As Copyable Subshell](run/TASK-110-render-working-dir-as-copyable-subshell.md)
- [x] [TASK-109: Support HTML Command Output Content Type](run/TASK-109-support-html-command-output-content-type.md)
- [x] [TASK-108: Support Command Working Directory](run/TASK-108-support-command-working-directory.md)
- [x] [TASK-107: Add Supported Features To First Release README](release/TASK-107-add-supported-features-to-first-release-readme.md)
- [x] [TASK-038: Include Release Commit History In README](release/TASK-038-include-release-commit-history-in-readme.md)
- [x] [TASK-106: Move Release Matrix To Tagged Releases](release/TASK-106-move-release-matrix-to-tagged-releases.md)
- [x] [TASK-105: Accept Scalar Cleanup Scripts](run/TASK-105-accept-scalar-cleanup-scripts.md)

- [x] Define `SPEC-001` in `docs/spec/` (help and discovery).
- [x] Define `SPEC-002` in `docs/spec/` (validate runbook input).
- [x] Define `SPEC-003` in `docs/spec/` (run runbook to markdown).
- [x] [TASK-021: Support Deferred Markdown Interpolation](run/TASK-021-support-deferred-markdown-interpolation.md)
- [x] [TASK-001: Implement SPEC-001 Help Placeholder](discovery/TASK-001-implement-help-placeholder.md)
- [x] [TASK-056: Warn About Background Commands Holding Command Pipes Open](validate/TASK-056-warn-about-background-commands-holding-command-pipes-open.md)
- [x] [TASK-002: Implement SPEC-002 Validate Command](validate/TASK-002-implement-validate-command.md)
- [x] [TASK-003: Implement SPEC-003 Run Command](run/TASK-003-implement-run-command.md)
- [x] [TASK-004: Support Command Exit Assertions](run/TASK-004-support-command-exit-assertions.md)
- [x] [TASK-005: Support Stdout Contains Assertions](run/TASK-005-support-stdout-contains-assertions.md)
- [x] [TASK-006: Support Command Timeouts](run/TASK-006-support-command-timeouts.md)
- [x] [TASK-007: Separate Runbook Execution and Rendering Modules](run/TASK-007-separate-runbook-execution-and-rendering-modules.md)
- [x] [TASK-008: Support Command Cleanup](run/TASK-008-support-command-cleanup.md)
- [x] [TASK-009: Support Output Content Types](run/TASK-009-support-output-content-types.md)
- [x] [TASK-010: Support DisplayFile Entries](display-file/TASK-010-support-display-file-entries.md)
- [x] [TASK-011: Add Generated File Marker](run/TASK-011-add-generated-file-marker.md)
- [x] [TASK-012: Apply Command Indentation](run/TASK-012-apply-command-indentation.md)
- [x] [TASK-013: Trim Command Output Trailing Whitespace](run/TASK-013-trim-command-output-trailing-whitespace.md)
- [x] [TASK-014: Use Unlabeled Fences For Plain Output](run/TASK-014-use-unlabeled-fences-for-plain-output.md)
- [x] [TASK-015: Support Output Rewrite Rules](rewrite/TASK-015-support-output-rewrite-rules.md)
- [x] [TASK-016: Extend Datetime Shift Formats And Default Base](rewrite/TASK-016-extend-datetime-shift-formats-and-default-base.md)
- [x] [TASK-017: Support Shared Datetime Shift Anchors And Custom Formats](rewrite/TASK-017-support-shared-datetime-shift-anchors-and-custom-formats.md)
- [x] [TASK-018: Enforce Global Datetime Shift Anchor Uniqueness](rewrite/TASK-018-enforce-global-datetime-shift-anchor-uniqueness.md)
- [x] [TASK-019: Support Cross-Command Datetime Anchor Reuse](rewrite/TASK-019-support-cross-command-datetime-anchor-reuse.md)
- [x] [TASK-020: Support Captured Output Variables](run/TASK-020-support-captured-output-variables.md)
- [x] [TASK-022: Support Markdown Interpolation For Earlier Captures](run/TASK-022-support-markdown-interpolation-for-earlier-captures.md)
- [x] [TASK-023: Support Captured Variables In Rewrite Replacements](rewrite/TASK-023-support-captured-variables-in-rewrite-replacements.md)
- [x] [TASK-024: Support Captured Variables In Rewrite Patterns](rewrite/TASK-024-support-captured-variables-in-rewrite-patterns.md)
- [x] [TASK-025: Support Rewrite Generated Capture Pairs](rewrite/TASK-025-support-rewrite-generated-capture-pairs.md)
- [x] [TASK-026: Change Default Output File To README Uppercase](run/TASK-026-change-default-output-file-to-readme-uppercase.md)
- [x] [TASK-027: Support Prerequisites Entry Type](prerequisite/TASK-027-support-prerequisites-entry-type.md)
- [x] [TASK-029: Support Keep Between Rewrite Rule](rewrite/TASK-029-support-keep-between-rewrite-rule.md)
- [x] [TASK-030: Support Keep Between Trim Markers](rewrite/TASK-030-support-keep-between-trim-markers.md)
- [x] [TASK-031: Rename Prerequisites Entry To Singular](prerequisite/TASK-031-rename-prerequisites-entry-to-singular.md)
- [x] [TASK-032: Implement Check Command](prerequisite/TASK-032-implement-check-command.md)
- [x] [TASK-033: Implement Import Command](import/TASK-033-implement-import-command.md)
- [x] [TASK-034: Expand Help Command Coverage](discovery/TASK-034-expand-help-command-coverage.md)
- [x] [TASK-035: Publish Official Release Assets](release/TASK-035-publish-official-release-assets.md)
- [x] [TASK-036: Include Commit Subject In Release README](release/TASK-036-include-commit-subject-in-release-readme.md)
- [x] [TASK-037: Support DisplayFile Line Ranges](display-file/TASK-037-support-display-file-line-ranges.md)
- [x] [TASK-039: Implement Example Command](example/TASK-039-implement-example-command.md)
- [x] [TASK-040: Expand Rewrite Example Coverage](rewrite/TASK-040-expand-rewrite-example-coverage.md)
- [x] [TASK-041: Make Example Topics Case-Insensitive And Richer](example/TASK-041-make-example-topics-case-insensitive-and-richer.md)
- [x] [TASK-042: Support Time-Only Datetime Shift](rewrite/TASK-042-support-time-only-datetime-shift.md)
- [x] [TASK-043: Implement Explain Command](explain/TASK-043-implement-explain-command.md)
- [x] [TASK-044: Include Command Output In Assertion Errors](run/TASK-044-include-command-output-in-assertion-errors.md)
- [x] [TASK-045: Support DisplayFile Indent Control](display-file/TASK-045-support-display-file-indent-control.md)
- [x] [TASK-046: Support File Assertion Checks](run/TASK-046-support-file-assertion-checks.md)
- [x] [TASK-047: Include Offending Entry In Human Validation Errors](validate/TASK-047-include-offending-entry-in-human-validation-errors.md)
- [x] [TASK-048: Improve Human Validation Guidance](validate/TASK-048-improve-human-validation-guidance.md)
- [x] [TASK-049: Make Keep Between End Optional](rewrite/TASK-049-make-keep-between-end-optional.md)
- [x] [TASK-050: Show Keep Between Markers Only Where Trimmed](rewrite/TASK-050-show-keep-between-markers-only-where-trimmed.md)
- [x] [TASK-051: Default To Automatic Command Process Cleanup](run/TASK-051-support-automatic-command-process-cleanup.md)
- [x] [TASK-052: Support Built-In Java Prerequisite Checks](prerequisite/TASK-052-support-built-in-java-prerequisite-checks.md)
- [x] [TASK-053: Treat Missing Process As No-op In Automatic Cleanup](run/TASK-053-treat-missing-process-as-no-op-in-automatic-cleanup.md)
- [x] [TASK-054: Add Verbose Run Progress Output](run/TASK-054-add-verbose-run-progress-output.md)
- [x] [TASK-055: Refine Verbose Run Time Formatting](run/TASK-055-refine-verbose-run-time-formatting.md)
- [x] [TASK-057: Support Multiline Cleanup Control Structures](run/TASK-057-support-multiline-cleanup-control-structures.md)
- [x] [TASK-058: Migrate Tasks Into Category Directories](repo-process/TASK-058-migrate-tasks-into-category-directories.md)
- [x] [TASK-060: Improve Rewrite Capture Failure Diagnostics](rewrite/TASK-060-improve-rewrite-capture-failure-diagnostics.md)
- [x] [TASK-083: Default Command Prerequisite Timeouts To Five Seconds](prerequisite/TASK-083-default-command-prerequisite-timeouts-to-five-seconds.md)
- [x] [TASK-084: Add Version Discovery Output](discovery/TASK-084-add-version-discovery-output.md)
- [x] [TASK-085: Add Selectable Verbose Progress Modes](run/TASK-085-add-selectable-verbose-progress-modes.md)
- [x] [TASK-086: Make Combined The Default Command Output Stream](run/TASK-086-make-combined-the-default-command-output-stream.md)
- [x] [TASK-087: Support RFC3339 Zulu Datetime Shift](rewrite/TASK-087-support-rfc3339-zulu-datetime-shift.md)
- [x] [TASK-088: Add Rust Quality And Dependency Hygiene Automation](repo-process/TASK-088-add-rust-quality-and-dependency-hygiene-automation.md)
- [x] [TASK-089: Replace Deprecated Serde YAML Dependency](repo-process/TASK-089-replace-deprecated-serde-yaml-dependency.md)
- [x] [TASK-090: Recognize SQL DisplayFile Fences](display-file/TASK-090-recognize-sql-display-file-fences.md)
- [x] [TASK-091: Recognize XML DisplayFile Fences](display-file/TASK-091-recognize-xml-display-file-fences.md)
- [x] [TASK-092: Place Imported Entry Types First](import/TASK-092-place-imported-entry-types-first.md)
- [x] [TASK-093: Declare Package License Metadata](repo-process/TASK-093-declare-package-license-metadata.md)
- [x] [TASK-094: Accept Scalar Prose Contents](validate/TASK-094-accept-scalar-prose-contents.md)
- [x] [TASK-095: Surface DisplayFile Indent In Example Output](example/TASK-095-surface-display-file-indent-in-example.md)
- [x] [TASK-096: Trim Scalar Output Caption Terminator Blank Lines](run/TASK-096-trim-scalar-output-caption-terminator-blank-lines.md)
- [x] [TASK-097: Add YAML Import Output Format](import/TASK-097-add-yaml-import-output-format.md)
- [x] [TASK-098: Format Imported YAML For Editing](import/TASK-098-format-imported-yaml-for-editing.md)
- [x] [TASK-099: Accept Scalar Command Scripts](run/TASK-099-accept-scalar-command-scripts.md)
- [x] [TASK-100: Add Local Verification Tool](repo-process/TASK-100-add-fail-fast-verification-script.md)
- [x] [TASK-101: Upgrade sha2 To 0.11](repo-process/TASK-101-upgrade-sha2-to-0-11.md)
- [x] [TASK-102: Review actions checkout v6 Upgrade](repo-process/TASK-102-review-actions-checkout-v6-upgrade.md)
- [x] [TASK-103: Review upload artifact v7 Upgrade](repo-process/TASK-103-review-upload-artifact-v7-upgrade.md)
- [x] [TASK-151: Use PR Flow For Protected Main](repo-process/TASK-151-use-pr-flow-for-protected-main.md)
- [x] [TASK-152: Make Branch Cleanup Conservative](repo-process/TASK-152-make-branch-cleanup-conservative.md)
- [x] [TASK-153: Add Reliable Post Merge Cleanup Tool](repo-process/TASK-153-document-squash-merge-cleanup-checks.md)
- [x] [TASK-154: Run Quality On All Pull Requests](repo-process/TASK-154-run-quality-on-all-prs.md)
- [x] [TASK-104: Default Example Output To YAML](example/TASK-104-default-example-output-to-yaml.md)
- [x] [TASK-061: Add Debug Run Diagnostics](run/TASK-061-add-debug-run-diagnostics.md)
- [x] [TASK-062: Support Command-Scoped Debug Diagnostics](run/TASK-062-support-command-scoped-debug-diagnostics.md)
- [x] [TASK-063: Separate DisplayFile Indent And Offset](display-file/TASK-063-separate-display-file-indent-and-offset.md)
- [x] [TASK-064: Support Variable RFC3339 Fractional Seconds](rewrite/TASK-064-support-variable-rfc3339-fractional-seconds.md)
- [x] [TASK-065: Add Patch Entry With Automatic Restore](run/TASK-065-add-patch-entry-with-automatic-restore.md)
- [x] [TASK-066: Add Patch Example Snippet](example/TASK-066-add-patch-example-snippet.md)
- [x] [TASK-067: Add DisplayFile Transformations](display-file/TASK-067-add-display-file-transformations.md)
- [x] [TASK-068: Add Skill Output Format To Explain Command](explain/TASK-068-add-skill-output-format-to-explain-command.md)
- [x] [TASK-069: Support YAML Runbook Input](run/TASK-069-support-yaml-runbook-input.md)
- [x] [TASK-070: Support Java Command Output Content Type](run/TASK-070-support-java-command-output-content-type.md)
- [x] [TASK-071: Prefer Datetime Shift Guidance In Explain](explain/TASK-071-prefer-datetime-shift-guidance-in-explain.md)
- [x] [TASK-072: Support Output Empty Line Trimming](run/TASK-072-support-output-empty-line-trimming.md)
- [x] [TASK-073: Surface Runbook Output Field Discovery In Help](discovery/TASK-073-surface-runbook-output-field-discovery-in-help.md)
- [x] [TASK-074: Document Output Empty Line Trimming In Explain](explain/TASK-074-document-output-empty-line-trimming-in-explain.md)
- [x] [TASK-075: Make Output Empty Line Trimming Default](run/TASK-075-make-output-empty-line-trimming-default.md)
- [x] [TASK-076: Surface DisplayFile Transform Discovery In Help](discovery/TASK-076-surface-display-file-transform-discovery-in-help.md)
- [x] [TASK-077: Document DisplayFile Transform Discovery In Explain](explain/TASK-077-document-display-file-transform-discovery-in-explain.md)
- [x] [TASK-078: Support Stdin Runbook Input](run/TASK-078-support-stdin-runbook-input.md)
- [x] [TASK-079: Support Command Output Stream Selection](run/TASK-079-support-command-output-stream-selection.md)
- [x] [TASK-080: Make Patch Application Non-Interactive](run/TASK-080-make-patch-application-non-interactive.md)
- [x] [TASK-081: Add Skill Frontmatter To Explain Export](explain/TASK-081-add-skill-frontmatter-to-explain-export.md)
- [x] [TASK-082: Minimize Skill Export To Discovery Entrypoint](explain/TASK-082-minimize-skill-export-to-discovery-entrypoint.md)

## Blocked

- (none)
