#!/usr/bin/env bash
# Explicit FT context maintenance; never signs, installs or restarts Core.
set -euo pipefail
umask 077
[ "$(id -u)" -eq 0 ] || { echo FT_REFRESH_REQUIRES_ROOT >&2; exit 77; }
script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)"
exec python3 -I -B "$script_dir/ft_context.py" "$@"
