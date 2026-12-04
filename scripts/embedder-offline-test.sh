#!/usr/bin/env bash
# Runs app-embedder's model tests in a network namespace with no interfaces up,
# so a runtime download of the model would fail (ADR 0058). Builds first, online.
# Where unprivileged user namespaces are off (Ubuntu's AppArmor default), via sudo.
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/fetch-embedder-model.sh >/dev/null
cargo test -p app-embedder --no-run
run=(cargo test --offline -p app-embedder -- --include-ignored)
if unshare --map-root-user --net true 2>/dev/null; then
  exec unshare --map-root-user --net -- "${run[@]}"
fi
exec sudo --preserve-env unshare --net -- setpriv --reuid="$(id -u)" --regid="$(id -g)" --init-groups \
  env PATH="$PATH" "${run[@]}"
