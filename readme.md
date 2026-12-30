# Stark Code

*(tangent from [Codet](https://github.com/noelpinto47/Codet) — renaming in progress, see checklist below)*

<img src="https://github.com/noelpinto47/Codet/blob/main/assets/icon.png" alt="Stark Code icon" width="240" />

**Stark Code** is an IDE where you write code exactly as you would anywhere else — no new syntax, no DSL to learn — but can also see it at a much higher level: a flowchart or hierarchy, derived straight from the real code, that shows how the logic connects.

> ⚠️ **Status: Under active development.** Stark Code is a tangent from the Codet project — early-stage, not feature-complete. Expect frequent changes.

## Overview

As AI writes more code, the hard part of software development shifts from typing syntax to trusting and understanding logic. For systems where correctness matters most — payments, security, anything critical — nobody can safely trust an AI's (or a summary's) account of what code does at face value. Stark Code closes that gap: it statically analyzes real code and derives a logic graph — never hand-written, never approximated — that can be viewed as a flowchart or hierarchy by engineers and non-engineers alike.

## Core principles

- **Derived, never authored.** The logic graph is always computed from real source code — there is no separate language to write it in.
- **Deterministic, no LLM in the structural loop.** The graph comes from static analysis (parsing + symbol/type resolution), never from an LLM's guess at what the code does.
- **Full fidelity.** Every decision branch is represented at every zoom level. Higher levels may collapse detail by default, the way an editor folds code — nothing is ever silently dropped.
- **Always in sync.** The graph regenerates from the real code automatically; it can't drift into a stale, misleading picture of what's actually running.
- **Lightweight and fast**, inherited from Codet's original goals: minimal memory/CPU footprint, instant file open/save, snappy typing and navigation.

## Goals

- Start with Java on the backend, with real symbol/type resolution (not just syntax parsing), targeting payments/security-grade rigor as the bar — not the target customer.
- A multi-level view (system overview → component map → class/module logic → function control flow), each level showing real decision diamonds, not simplified-away ones.
- A live panel showing the flowchart/hierarchy for whatever you're editing.
- Free and open, built for broad adoption rather than an enterprise sales motion.

## 🚧 Current status

| Feature | Status |
| --- | --- |
| Basic text editing | 🔨 In progress |
| Syntax highlighting | 🔨 In progress |
| Java parser + symbol resolution | 📋 Planned |
| Logic graph extraction | 📋 Planned |
| Flowchart/hierarchy view | 📋 Planned |

## Development

See [instructions.md](instructions.md) for prerequisites and instructions for building, running, watching, and checking the project.

## Renaming checklist (Codet → Stark Code)

Tracking the rename in the project itself — delete this section once done.

- [x] `Cargo.toml`: `package.name`, and the binary name if set explicitly
- [x] Any `codet`/`Codet` identifiers in source (module paths, struct/binary names, log prefixes)
- [ ] Project directory name on disk
- [ ] Git remote / GitHub repo name (then update the links in this README)
- [ ] `LICENSE`/`CONTRIBUTING` file headers, if they name the project
- [ ] Icon/asset paths (still pointing at the old Codet repo above)
- [ ] Any crates.io / package registry listing, if published anywhere under the old name
- [ ] CI config (workflow names, badge URLs), if any exists yet

Built with ❤️ for developers.
