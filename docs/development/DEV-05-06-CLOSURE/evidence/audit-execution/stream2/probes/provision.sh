set -eu
mkdir -p /data/secrets/a/key /data/secrets/b/key /data/secrets/error/key /data/payload/nested /data/bad-payload
printf '%s' CROSS_S2_PRIVATE_ALPHA > /data/secrets/a/key/1
printf '%s' CROSS_S2_PRIVATE_BETA > /data/secrets/b/key/1
printf '\377' > /data/secrets/error/key/1
printf 'a' > /data/payload/alpha
printf 'b' > /data/payload/nested/beta
ln -s /data/payload/alpha /data/bad-payload/link
chown -R 10001:10001 /data /control
find /data -type d -exec chmod 755 {} +
chmod 600 /data/secrets/*/key/1
chmod 755 /control
