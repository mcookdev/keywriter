# Rename Klassifier to Keywriter

## Intent

"Klassifier" describes the mechanism (classifying photos). The new name,
Keywriter, describes the result: keywords written to your photos.

## Goals

- Keywriter everywhere the plugin, its apps, source, build tooling and current
  docs use the old name.
- The user's own keyword presets carry over.

## Non-goals

- Changing behaviour, window layout, presets or the model.
- Changing the icon artwork. Its file names and title are renamed.
- Carrying over remembered settings (last preset, hints, checkbox, window
  positions and the like). They start fresh.
- Rewriting history: old specs, plans, commits, tags and releases keep the old name.
- Renaming the local project folder.

## Approaches

- **A. Visible name only:** smallest, but folders, apps, log and code keep the old name.
- **B. Full rename, same plugin ID:** consistent apart from the ID, and keeps
  remembered settings.
- **C. Full rename, new plugin ID (chosen by the user):** no old name left in the
  plugin. Lightroom treats it as a new plugin, so remembered settings are lost.

## Design

| Item | New value |
|---|---|
| Plugin name | `Keywriter` |
| Plugin ID | `io.github.mcookdev.keywriter` |
| macOS bundle ID | `io.github.mcookdev.keywriter.ui` |
| Plugin folder | `Keywriter.lrplugin` |
| Main Lua file | `Keywriter.lua` |
| Rust folder and crate | `keywriter/`, `keywriter` |
| Apps | `keywriter`, `keywriter-ui` (`.exe` on Windows), `Keywriter.app` |
| Assets | `keywriter.svg`, `.ico`, `.icns`, `.png` |
| Log | `Keywriter.log` |
| User presets folder | `Keywriter Label Sets` |
| Release zips and titles | `Keywriter-…` |

The same rename applies to the header lines passed between the plugin and apps
(`#keywriter`, `#keywriter-ui`), temp file and label cache prefixes, CI
workflows, scripts, `.gitignore`, README, CLAUDE.md, release notes and
third-party notices. The menu command stays **Classify Photos**.

**Presets.** When the plugin needs the user presets folder, if
`Klassifier Label Sets` exists and `Keywriter Label Sets` doesn't, it renames
the old one, including the list of hidden built-ins. If both exist, it uses the
new one and leaves the old one alone. If the rename fails, it logs why and shows
an error rather than silently starting with no user presets. This is the only
place the old name remains in the plugin.

**Switching over.** `make deploy` writes to a new `Keywriter.lrplugin` folder
and doesn't touch the old one. The user removes the old plugin (Windows: Plug-in
Manager > Remove; macOS: delete its folder from Modules) and, on Windows, adds
the new one. Both would otherwise show a "Classify Photos" command. The README
and release notes say this. Nothing is deleted automatically.

**GitHub.** The repository rename (`mcookdev/klassifier` to
`mcookdev/keywriter`) is a separate step that needs the user's go-ahead. The new
URLs (`LrPluginInfoUrl`, README) are used only if it happens; until then they
stay as they are.

**Version.** 4.0.0, since the installation changes (`make bump PART=major`).

## Done when

- `make test`, `make clippy` and `make build` pass in WSL. macOS isn't checked
  locally.
- A search for "klassifier", ignoring case, finds only the preset migration, the
  switching-over instructions, the GitHub URLs (if the repo isn't renamed) and
  historical docs.
- In Lightroom, after switching over, the plugin shows as Keywriter, the user's
  presets are listed, and classifying and saving keywords work.
