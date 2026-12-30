# CS2Kit for Mac delivery plan

This is the follow-up to the [original experiment plan](development-plan.md).
Phase numbers below refer to product delivery. The current CLI remains the supported
installer while native features earn parity. The goal is a Mac app that can install,
repair and launch a managed runtime without a checkout, Python or Homebrew.

**CONFIRMED** [fresh installation evidence](../../research/runtime-support-2026-12-29.md)
covers setup and Steam's sign-in window on one M2 Pro. The follow-up
[practice run](../../research/native-practice.md) covers manual Steam login,
the DXMT update and local rounds. Other Macs remain unverified. The original
[measured results](measured-results.md) describe a different package set.
Treat proposed thresholds and estimates here as planning choices, not measurements.

## Work in progress

- **T-035–037** belong to [the installer repair](https://github.com/piwas-21/cs2-apple-silicon/pull/23).
- **T-038** has a [local inventory tool](../../native/inventory.rs).
  **CONFIRMED** comparing both reviewed archives produced 45 identical target
  files totaling 89,312,076 bytes for the CLI. The native runtime went from
  44 in 0.2.0 to 39 in 0.2.1. Source builds and independent hosting remain open.
- **T-042–045** have a [Rust app](../../native/README.md) using AppKit directly.
  Includes preflight, progress, installation, Steam handoff, launch options,
  runtime verification, graceful shutdown, diagnostics, optional Dust II startup
  checks, offline runtime repair and rollback across graphics versions. Existing
  libraries remain separate. Migration and cancellation still need work.
- **T-046–054** have a [device and package record](../../research/native-mac-2026-12-30.md).
  The DMG has a local signature. Developer ID, notarization, multi-device
  validation, alternate translation and actual game benchmarks remain open.
  The [earlier checker](../../research/native-check-2026-12-29.md) was a prototype.
  The new app uses Rust for the interface and engine management.

- **T-053–054** now have a [standalone D3D11 test and local frame report](../../research/native-pacing.md).
  The initial cache experiment measured a shorter first pass on the M2 Pro.
  Steady-state performance and gameplay gains remain unproven.

## Delivery sequence

| Phase | First deliverable | Depends on | Planning estimate for one engineer |
|---|---|---|---|
| 1. Recover installation | CLI repair, real source monitoring | Current engine | Days, then ongoing monitoring |
| 2. Own the runtime | Reproducible dependency inventory, signed runtime | 1 | 4–8 weeks including source and licence work |
| 3. Native app | Read-only preflight, then guided installation and launch | Preflight can start now, install needs 2 | 4–8 weeks |
| 4. Distribution | Notarized app, verified updates and recovery | 2 and 3 | 2–4 weeks plus signing access |
| 5. Device coverage | Compatibility records and release matrix | Start on 1, rerun on 4 | 2–4 weeks with hardware access |
| 6. CPU translation | Separate feasibility report | Baseline from 5 | Time-box first experiment to 2 weeks |
| 7. Performance | Per-device profiles with reproducible results | 5, separately for 6 | 2–4 weeks per tuning cycle |

Ship the repaired installer first. Keep native work in separate feature PRs to
develop. Preserve current branch protections, scanner gates and the promotion
and back-sync steps in [CI policy](ci-security.md). The translation experiment
does not gate releases on validated Rosetta machines.

## 1. Recover installation and detect drift

- **T-035.** Keep the tested Sikarugir engine and DXMT pairing. Verify the complete
  support archive before looking up fixed regular members. Reject missing,
  duplicated, linked, oversized and corrupt inputs. Switch sources only for
  availability failures. Rerun after partial extraction without clearing the cache.
- **T-036.** Exercise all seven steps with an isolated home, library and prefix.
  Confirm the actual Steam client, library link, launcher identity and signature.
  Start Steam, verify update and login window creation, stop the test prefix.
  Retest a missing app parent, explicit proxy, offline cache and an interrupted
  download. Collect a second Mac result independently.
- **T-037.** Run the live source check daily and before distributing a release.
  It must detect a missing primary even when fallback works. On failure, identify
  the changed artifact, check upstream provenance, review new bytes and contents,
  repeat the isolated install and update pins through a PR. Never auto-accept a digest.
  Continue offline regressions on every PR.

**Exit.** A new user reaches the official Steam login with no manual library staging.
Report Mac coverage separately. If both packages disappear, preserve installed
runtimes, stop before altering Wine and publish a reviewed recovery path.

## 2. Build and maintain a runtime

- **T-038.** Generate a deterministic file manifest from both verified inputs, including
  source member, target ABI name, digest and byte size. Reject differing outputs.
  Record why each component is present. Audit Mach-O architectures, deployment
  targets, dependency paths, dynamic loads and optional codecs on a clean Mac.
- **T-039.** For every library record exact source, patch set, toolchain, configure
  flags, SPDX identifier, required notices and source availability. Resolve unknown
  origins and redistribution rights before hosting binaries. Produce an SBOM, build
  recipe and source bundle alongside artifacts. Keep Valve content at Valve.
- **T-040.** Start with libinotify, then TLS and fonts, then the audio and media chain,
  followed by a pinned Wine build with MSync and exported macdrv functions. Build
  DXMT separately and preserve its builtin layout. Verify identical clean build
  inputs on two runners. Compare unsigned outputs and investigate differing bytes
  before signing. Keep compatibility patches small, upstreamable and versioned.
- **T-041.** Produce immutable versioned artifacts, a signed compatibility manifest
  with file lengths, hashes, min OS, architectures, recipe and expiry, and independent
  storage locations. Keep the trust root in the app. Document key rotation,
  revocation and an emergency withdrawal drill. Validate permissions, signatures,
  archive boundaries and available space before promoting a new version.

**Exit.** Install twice from clean caches without the external support archives,
then with the primary store unavailable. Confirm the same library identities,
Wine boot, Metal view, Steam UI, audio, input and an offline map. Until then keep
the checked download path. Never republish the old wrapper.

## 3. Native Rust core and AppKit interface

- **T-042.** Start with Mac preflight checks. Report hardware, OS, Rosetta
  evidence and storage for the selected volume. AppKit presents actionable
  blockers and unknowns. Keep identifiers, account data and paths out of reports.
- **T-043.** Add a versioned request and event contract. Rust owns a per-install
  lock, a durable operation journal, cancellation, progress in bytes, verified
  temporary downloads, bounded extraction and activation. AppKit owns navigation,
  permissions and explicit decisions. Test the transitions check → download →
  verify → stage → configure → validate → ready. At each boundary inject a crash,
  resume or roll back, and prove no other prefix or shared library changed.
- **T-044.** Discover existing prefixes using their recorded Wine roots, including
  custom paths and spaces. Preview disk costs and library moves, require confirmation
  for migration, preserve manifests, settings, saves and benchmark history. Never
  start a competing Steam or stop a different prefix. Keep the CLI usable during migration.
- **T-045.** Implement Steam handoff, first-install guidance, guarded Play,
  graceful Quit, Repair and a redacted diagnostic export with preview. No password
  fields, QR capture, game binary writes, hooks, VAC changes or process-wide kills.
  Test light and dark modes, keyboard and VoiceOver, large text and external displays.

**Exit.** A Mac without Git, Python or developer tools completes install, relaunch,
repair and uninstall. Run the existing CLI security fixtures as parity tests before
switching the default. Keep the CLI available until each behavior is demonstrated.

## 4. Ship safely and recover

- **T-046.** Separate app, runtime and game data. Use an app-specific support folder
  for versioned runtimes and receipts. Check space for the staged version, rollback
  and library on their actual volumes. Keep the active version intact during download.
- **T-047.** Use a protected release job with Developer ID, minimum required
  entitlements and hardened runtime. Sign inside out. Verify nested signatures,
  package the DMG, notarize, staple and test Gatekeeper from a quarantined download
  on a clean account. See [Apple's distribution guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
- **T-048.** Verify metadata and payloads independently. Reject expired, revoked,
  downgraded and corrupt updates. Delay switching while Steam or CS2 runs. Activate
  atomically on one volume, record a health check, and retain the previous known-good
  runtime. Back up mutable bottle configuration before schema changes. Test rollback
  after lost power, disk exhaustion, a bad signature and failure to start Steam.

**Exit.** A signed build passes clean install, upgrade, interrupted upgrade, offline
launch and rollback on two Macs. Uninstall preserves game data by default. Local
ad hoc signatures only support development.

## 5. Establish hardware coverage

- **T-049.** Maintain a run record per chip, GPU core count, RAM, OS build,
  display, power mode, runtime revision, Steam build, game build, profile and date.
  Start with M1 Air 8 GB, M2 Pro 32 GB, and available M3/M4/M5 base and Pro machines.
  Include candidate macOS 15–27 releases where hardware permits. A missing result
  stays unknown. Label pass, fail, blocked and untested separately for each step.
- **T-050.** Run fresh install, interrupted resume, existing-library migration,
  proxy handling, Steam update, manual sign-in, offline practice, audio, mouse,
  sleep, HDMI change, relaunch, update, rollback and uninstall. Include paths with
  spaces and a standard account. Keep offline checks distinct from participation
  in secure matches. Follow [the original acceptance gates](development-plan.md)
  before any competitive readiness claim.

**Exit.** Publish only tested combinations with reproducible reports and known
limitations. A failure on one configuration blocks that claim, not unrelated cells.

## 6. Test a future without general Rosetta

- **T-051.** Track [Apple's Rosetta support](https://support.apple.com/en-us/102527).
  Do not assume a game exception covers Steam or Wine. Check the actual binary
  architectures and run a signed test executable before declaring support.
- **T-052.** In a separate prefix, inventory ARM64 Wine, ARM64EC DXMT and compatible
  CPU translation options. [DXMT 0.81](https://github.com/3Shain/dxmt/releases/tag/v0.81)
  is a candidate. First prove availability on macOS, distribution rights, OS
  compatibility and a working x86-64 process. Then try a D3D11 sample, Steam UI,
  manual login, offline CS2, audio and input. Record the first failing boundary.

**Exit.** Publish go or no-go with evidence. Stop if platform support or legitimate
Steam operation is absent. Keep experiments isolated from stable installs and
never work around anti-cheat.

## 7. Tune measured bottlenecks

- **T-053.** Use the [benchmark protocol](../benchmarking.md). Fix game build,
  map, graphics settings, resolution, power and thermal conditions. Separate cold
  shader compilation and warm steady state. Discard three warm-ups and compare
  medians across five runs, including average FPS, 1% lows, frame times, memory
  pressure, launch latency and crashes. Record unmeasured cells explicitly.
- **T-054.** Change one setting at a time. Start with profiles, resolution,
  shader cache and synchronization. Propose C++ changes to the compatibility
  projects only after profiling, with standalone reproductions and regression
  tests. Keep engine work outside game binaries and the launcher.

**Exit.** Promote a profile only when repeated gains exceed baseline variation
without regressions in input, audio, frame pacing or stability. Keep the previous
profile selectable and rerun after Steam, macOS or game updates.
