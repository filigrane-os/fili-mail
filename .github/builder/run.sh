#!/bin/sh
# Run a make target in the builder image, with the sources, the crates and the target directory of the workspace.
#   .github/builder/run.sh IMAGE TARGET...
set -eu
image=$1
shift
mkdir -p .cache/cargo .cache/target
status=0
docker run --rm -v "$PWD":/src -w /src -e CARGO_HOME=/src/.cache/cargo -e CARGO_TARGET_DIR=/src/.cache/target \
    -e CARGO_INCREMENTAL=0 "$image" make "$@" || status=$?
# The container writes as root: give the files back, or the cache cannot be saved
sudo chown -R "$(id -u):$(id -g)" .cache
exit $status
