<!-- The notes .github/workflows/release.yml puts on each release, before the commits since the
last one. It fills in @-placeholders: the version, the build, the commit and the Build run. -->
Keywriter @VERSION@, build @BUILD@: [built by this run](@RUN_URL@) from @SHA@.

## Installing

Download the zip for your platform below. Each one is the whole plugin: the apps, ONNX Runtime and the SigLIP model.

**Windows**

1. Right-click the zip, choose **Properties**, tick **Unblock** and click **OK**, so Windows doesn't block the files inside.
2. Extract it to a folder of your own, such as `C:\Users\<you>\lr-plugins`.
3. In Lightroom Classic, go to **File > Plug-in Manager**, click **Add** and select the extracted `Keywriter.lrplugin` folder.

**macOS (Apple Silicon, macOS 14 or later)**

1. Unzip it and move `Keywriter.lrplugin` to `~/Library/Application Support/Adobe/Lightroom/Modules`.
2. The app isn't notarized, so clear the flag macOS puts on downloads:
   `xattr -dr com.apple.quarantine ~/Library/Application\ Support/Adobe/Lightroom/Modules/Keywriter.lrplugin`
3. Restart Lightroom Classic. It loads the plugin from that folder at startup.

To update, replace the old `Keywriter.lrplugin` folder with the new one.

**Coming from Klassifier (before 4.0.0)?** Remove it: on Windows with **Remove** in the Plug-in Manager, on macOS by deleting `Klassifier.lrplugin` from the Modules folder while Lightroom is closed. Then install Keywriter as above. Your keyword presets carry over; remembered settings start fresh.
