#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 1 ]]; then
    echo "Usage: bash run.sh NEW_OUTPUT_DIRECTORY" >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$1"
cd "$1"
"${CXX:-c++}" -O3 -std=c++20 -I"$here/../../include" -I"$here/.." "$here/project.cpp" \
    "$here"/../{expression,growth,geometry,optics}.cpp -o project
for mode in exact overlap; do
    echo "$mode"
    python3 "$here/compare.py" ./project "$mode" | tee "$mode.txt"
done
