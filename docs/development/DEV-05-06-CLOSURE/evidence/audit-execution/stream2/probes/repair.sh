set -eu
n=0
while ! test -f /control/ready; do
  n=$((n+1)); test "$n" -le 300; sleep 0.1
done
# Test-only writer. Product container has this data volume read-only.
printf '%s' CROSS_S2_PRIVATE_REPAIRED > /data/secrets/error/key/1
chmod 600 /data/secrets/error/key/1
printf go > /control/go
