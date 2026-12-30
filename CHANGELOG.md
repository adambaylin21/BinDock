# Changelog

All notable changes to BinDock are documented here. The format loosely follows
[Keep a Changelog](https://keepachangelog.com/) and versions use
[Semantic Versioning](https://semver.org/).

## [Unreleased]

- Add CLI help and version flags and identify unknown commands in usage errors.

## [0.1.0] — 2026-12-24

First public release of BinDock: a no-Docker mini-PaaS for small VPS instances.

### Added

- Single Rust binary with two modes: **panel** (web UI + REST API + MCP) and
  **host agent** (root, unix socket, typed allowlisted ops).
- SQLite desired-state store with WAL, app CRUD, automatic port allocation
  (10100–10999), health-gated deploys and automatic rollback.
- Hardened systemd unit generation per app: dedicated `app-<name>` user,
  `ProtectSystem=strict`, `ProtectHome`, `PrivateTmp`, `NoNewPrivileges`,
  `MemoryMax`, `CPUQuota`, `ReadWritePaths=DATA_DIR`.
- `process` backend for local development and end-to-end tests without
  root/systemd.
- Encrypted env/secrets with ChaCha20-Poly1305; secrets masked in API.
- Token system: admin token (SHA-256 hash stored), scoped API tokens
  (`read`/`deploy`/`admin`, optional per-app restriction), app tokens for
  `/auth/verify` (Caddy `forward_auth`).
- Audit log, app metrics (RSS/uptime/disk), host resources dashboard
  (CPU, RAM, swap, disk, load, uptime), read-only MCP (`list_apps`,
  `app_status`, `app_logs`).
- Zip package support: `bindock.toml`, `bin/<binary>`, `files/**`, optional
  `pack.toml` with `[apt]`, pinned `[pip]` packages into a per-app venv, and
  verification-only `[check]` commands.
- Dependency install safety: admin scope + `plan_hash` confirmation bound to
  app/version/pack/body; zip-slip/symlink/duplicate/size checks; streaming
  decompression limits; per-app env rebuild when pack changes or env is damaged.
- Packaging guide at `/help`, developer guide, Rust and Go templates, deploy
  scripts and smoke test.
- Automatic migration from legacy `apps/<name>/env` file to `env.vars` and
  app user ownership/chown fixes.
- GPL-free MIT license, security policy, contributing guide, code of conduct,
  issue/PR templates, CI and release workflows.

### Security

- Agent socket `0660` owned by panel user/group with `SO_PEERCRED` check.
- Systemd args quoted/escaped; agent re-validates every spec; no shell strings.
- `[check]` commands restricted to bare program + simple `--flags`; run as the
  app user, never root.
- Dependency runners drain output continuously, enforce timeouts, kill the
  whole process group, and bound output memory.
- Zip entries validated against traversal, symlinks, duplicates, and real
  decompressed size limits.

[0.1.0]: https://github.com/adambaylin21/BinDock/releases/tag/v0.1.0
