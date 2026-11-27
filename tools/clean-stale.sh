#!/bin/sh
# Removes the klassifier crate's old build outputs when its version has changed since the last
# build. Cargo builds every version as new files (the version is part of its hash for them), so
# the exes and test programs of each version (about 0.5 GB with debug info) would pile up in
# klassifier/target. The dependencies' builds are kept, so only this crate is rebuilt.
# `cargo clean -p klassifier` misses some of them, so this deletes them by name.
# Usage: tools/clean-stale.sh   (run by make before each cargo build, test and clippy)
set -eu

cd "$(dirname "$0")/../klassifier"
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)
stamp=target/.built-version
[ "$(cat "$stamp" 2>/dev/null || true)" = "$version" ] && exit 0

if [ -d target ]; then
	echo "Version $version: removing old klassifier build outputs"
	# The crate's targets: the lib, the two exes, and a test program per tests/*.rs.
	names="klassifier klassifier_ui libklassifier $(cd tests && ls *.rs 2>/dev/null | sed 's/\.rs$//' | tr '\n' ' ')"
	# Each profile folder: target/{debug,release} and target/<triple>/{debug,release}.
	for profile in target/debug target/release target/*/debug target/*/release; do
		[ -d "$profile" ] || continue
		for name in $names; do
			rm -rf "$profile"/deps/"$name"-* "$profile"/incremental/"$name"-* \
				"$profile"/.fingerprint/"$name"-* "$profile"/build/"$name"-*
		done
	done
fi
mkdir -p target
echo "$version" > "$stamp"
