#!/bin/sh
# Build the controller of the co-simulation that a file belongs to, ready to debug:
#
#   sh hrw/scripts/build-controller.sh <any file of the co-simulation's folder>
#
# VS Code's "Debug co-simulation controller" runs this with the file in the focused tab, so
# one debug entry serves every co-simulation in hrw/examples/cosim (Doug, 2026-12-29). A
# co-simulation is a folder holding rumoca-scenario.toml and controller/CMakeLists.txt; the
# nearest one at or above the file is meant. When the file is in none (Rumoca's executor, say,
# where the plant has just stopped), it is the one built last.
#
# The debugger needs one path that never changes, so this leaves two links:
#   hrw/.hrw-bridge/controller        the co-simulation's folder
#   <folder>/build/debug/controller   its program, the one named as the CMake project is
set -eu

bridge=$(cd "$(dirname "$0")/.." && pwd -P)/.hrw-bridge
current=$bridge/controller

is_cosim() { [ -f "$1/rumoca-scenario.toml" ] && [ -f "$1/controller/CMakeLists.txt" ]; }

folder=$(cd "$(dirname "$1")" && pwd -P)
while [ "$folder" != / ] && ! is_cosim "$folder"; do
    folder=$(dirname "$folder")
done
if ! is_cosim "$folder"; then
    if ! is_cosim "$current"; then
        echo "error: $1 is in no co-simulation (a folder with rumoca-scenario.toml and" >&2
        echo "controller/CMakeLists.txt). Focus the tab of a file in one, then start again." >&2
        exit 1
    fi
    folder=$(cd "$current" && pwd -P)
    echo "$1 is in no co-simulation: using the last one."
fi
echo "Controller of $folder"

# The normal build too, because Rumoca reads the message schema from it (build/*.bfbs):
# built apart, a change to the schema would reach one side only.
cd "$folder"
cmake -S controller -B build
cmake --build build
cmake -S controller -B build/debug -DCMAKE_BUILD_TYPE=Debug
cmake --build build/debug

program=$(sed -n 's/^CMAKE_PROJECT_NAME:STATIC=//p' build/debug/CMakeCache.txt)
if [ ! -x "build/debug/$program" ]; then
    echo "error: no program named $program was built. In controller/CMakeLists.txt, give" >&2
    echo "project() and the controller's add_executable() the same name." >&2
    exit 1
fi
ln -sfn "$program" build/debug/controller
mkdir -p "$bridge"
ln -sfn "$folder" "$current"
