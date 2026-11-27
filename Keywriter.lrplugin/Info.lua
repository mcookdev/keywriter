--[[----------------------------------------------------------------------------
  Info.lua
  Keywriter plugin for Lightroom Classic.
------------------------------------------------------------------------------]]

return {
	LrSdkVersion = 6.0,
	LrSdkMinimumVersion = 6.0,

	LrToolkitIdentifier = 'io.github.mcookdev.keywriter',
	LrPluginName = "Keywriter",
	LrPluginInfoUrl = "https://github.com/mcookdev/klassifier",

	-- Adds "Classify Photos" under File > Plug-in Extras
	LrExportMenuItems = {
		{
			title = "Classify Photos",
			file = "Keywriter.lua",
		},
	},

	-- Adds "Classify Photos" under Library > Plug-in Extras
	LrLibraryMenuItems = {
		{
			title = "Classify Photos",
			file = "Keywriter.lua",
		},
	},

	VERSION = { major = 4, minor = 0, revision = 0, build = 78 },
}
