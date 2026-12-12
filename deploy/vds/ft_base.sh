#!/bin/sh
# Explicit operator invocation only. Never called by Core/service startup.
set -eu
if [ "${GENEZIS_FT_PROFILE:-}" != operator-v1 ] || [ "$(id -u)" != 0 ]; then
  printf 'FT_BASE_OPERATOR_REQUIRED\n' >&2
  exit 78
fi
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
# Source layout. A packaged layout supplies this explicit protected driver path.
driver=${GENEZIS_FT_BASE_DRIVER:-$script_dir/../../scripts/release/ft_base.py}
exec python3 "$driver" "$@"
