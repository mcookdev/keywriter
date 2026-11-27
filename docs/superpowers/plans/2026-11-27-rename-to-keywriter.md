# Rename to Keywriter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the plugin, apps, code, tooling and current docs from Klassifier to Keywriter, carrying over the user's keyword presets.

**Architecture:** A mechanical rename in one pass (the Lua and Rust sides share file names and header lines, so they change together), then one new piece of behaviour: renaming the user presets folder.

**Tech Stack:** Lua 5.1 (Lightroom SDK), Rust, Slint, make, shell, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-11-27-rename-to-keywriter-design.md`

## Global Constraints

- `Klassifier` → `Keywriter`, `klassifier` → `keywriter`, in file names and contents.
- Plugin ID `io.github.mcookdev.keywriter`; macOS bundle ID `io.github.mcookdev.keywriter.ui`.
- Menu command stays **Classify Photos**. "Classify" and "classification" wording stays.
- GitHub URLs stay `github.com/mcookdev/klassifier` (the repo isn't being renamed in this plan).
- `docs/superpowers/` is historical: don't edit older specs and plans.
- No changes to behaviour, layout, presets, model or icon artwork. No migration of remembered settings.
- Version 4.0.0 build 78. One commit at the end (`4.0.0 build 78: renamed to Keywriter`), including the spec and this plan. No push.
- Don't delete or change the old deployed plugin folder or the user's presets by hand.

## Review Focus

- Both presets folders exist (even if the new one is empty): the new one is used, the old one is untouched.
- The move fails, or reports success but the new folder isn't there: an error is shown, and no empty new folder is created.
- `Klassifier Label Sets` is a file, not a folder: it's left alone and a new presets folder is made.
- Neither folder exists (new user): no error, and the new folder is made as before.
- Leftover gitignored build outputs under the old paths: the build must not use them.

---

### Task 1: Mechanical rename

**Files:**
- Rename (`git mv`): `Klassifier.lrplugin/` → `Keywriter.lrplugin/`; its `Klassifier.lua` → `Keywriter.lua`; `klassifier/` → `keywriter/`; `src/bin/klassifier-ui/` → `src/bin/keywriter-ui/`; `assets/klassifier.{svg,ico,icns,png}` → `assets/keywriter.*`
- Modify: every tracked file matching `git grep -il klassifier -- . ':!docs'`, except `README.md` and `tools/release-notes.md` (Task 3)

**Interfaces:**
- Produces: apps `keywriter` and `keywriter-ui`; headers `#keywriter` and `#keywriter-ui`; `Options.userLabelSetDir()` returns `<appData>/Keywriter Label Sets`.

- [ ] **Step 1:** Run `make bump PART=major`. Expected: `Version 4.0.0 build 78`.
- [ ] **Step 2:** Run `make clean`, so no build cache holding old absolute paths moves with the folder. `dist/` and `target/` are build outputs only.
- [ ] **Step 3:** Do the `git mv` renames above.
- [ ] **Step 4:** Replace both capitalizations in the files listed above. Leave `LrPluginInfoUrl` and other `github.com/mcookdev/klassifier` URLs unchanged. Check that `Info.lua` has the new ID and both menu entries point to `Keywriter.lua`.
- [ ] **Step 5:** Run `(cd keywriter && cargo fmt)`, then `make test && make clippy && make build`. Expected: all exit 0, the Lua check prints `Lua syntax OK` (not skipped), and `Cargo.lock` names the `keywriter` package.
- [ ] **Step 6:** Review `git diff -M --stat` and the content diff. Expected: only name changes, formatting and the version; icon binaries are 100% renames.

### Task 2: Presets folder migration

**Files:**
- Modify: `Keywriter.lrplugin/Options.lua` (constants near `USER_LABEL_SET_DIR`; start of `Options.ask`)
- Test: throwaway `migrate_test.lua` in the session scratchpad (the repo has no Lua test harness)

**Interfaces:**
- Produces: `Options.migrateUserLabelSetDir()` returns `true` when there's nothing to do or the move worked, else `false, reason` (string).

- [ ] **Step 1: Write the failing test.** Run it with `lua5.1`. Stub `import` to return fakes for `LrFileUtils` (`exists` returns `'directory'`, `'file'` or `false` from a table; `move` and `createAllDirectories` record calls and edit the table), `LrPathUtils.child` (joins with `/`), `LrPathUtils.getStandardFilePath` (returns `/app`) and empty tables otherwise; stub `require` and `_PLUGIN`. Load `Options.lua` with `loadfile` for each case. With `old = '/app/Klassifier Label Sets'` and `new = '/app/Keywriter Label Sets'`, assert:
  - old directory only: returns `true`; exactly one move, `old` → `new`
  - neither: `true`; no move
  - new only: `true`; no move
  - both: `true`; no move
  - old is a file: `true`; no move
  - move returns `false, 'denied'`: returns `false` and a reason containing `denied`
  - move returns `true` but changes nothing: returns `false`
  - `Options.ask` with a failing move: returns `nil`, calls `LrDialogs.message` once with `'critical'`, and never calls `createAllDirectories`
- [ ] **Step 2:** Run it. Expected: FAIL, `migrateUserLabelSetDir` is nil.
- [ ] **Step 3:** Implement. The old name `'Klassifier Label Sets'` is a local constant with a comment saying why it's there. Use `LrFileUtils.move`, and treat it as successful only if `new` then exists as a directory. `Options.ask` calls the function before it creates `userDir`. On failure it logs with `logger:error`, shows a critical `Classify Photos` dialog giving both paths and the reason, and says to rename the folder by hand. It then returns `nil`. The hidden-preset list is inside the folder, so it moves too.
- [ ] **Step 4:** Run the test and `make lint`. Expected: all cases pass; `Lua syntax OK`.

### Task 3: Docs, verification, deploy, commit

**Files:**
- Modify: `README.md`, `tools/release-notes.md`

- [ ] **Step 1:** Rename in both files, keeping GitHub URLs. In the README's "Updating the plugin" section add "Switching from Klassifier": deploy or install; remove the old plugin (Windows: **Plug-in Manager > Remove**, then **Add** the new folder; macOS: quit Lightroom and delete `Klassifier.lrplugin` from Modules, then restart); presets carry over; remembered settings start fresh; the old folder can be deleted. Put the same steps, briefly, in the release notes. Check sentences using "a Klassifier"/"a klassifier" read correctly.
- [ ] **Step 2:** Run `git grep -in klassifier -- . ':!docs/superpowers'`. Expected: only the `Options.lua` migration constant and its comment, the switching instructions, and GitHub URLs. Also `git ls-files | grep -i klassifier | grep -v '^docs/superpowers/'` prints nothing.
- [ ] **Step 3:** Run `make test && make clippy && make deploy`. Expected: exit 0, and `Deployed to ...\Keywriter.lrplugin` (WSL path). All builds in this plan are one undeployed version, so there's a single bump.
- [ ] **Step 4:** Commit everything with the message in Global Constraints plus the session's attribution line. `git status` is then clean.
- [ ] **Step 5:** Ask the user to switch over in Lightroom and check: the plugin shows as Keywriter, their presets and hidden built-ins are there (this is the only real test of `LrFileUtils.move` on a folder), and classifying and saving keywords work.
