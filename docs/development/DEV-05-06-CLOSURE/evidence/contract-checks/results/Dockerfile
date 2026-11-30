FROM debian:bookworm-slim
COPY probe /probe
RUN chmod 755 /probe && mkdir -p /secrets/key /secrets/profiles/nested && printf "synthetic-A\n" >/secrets/key/1 && printf "synthetic-recovery\n" >/secrets/profiles/nested/1 && chown -R 10001:10001 /secrets && find /secrets -type d -exec chmod 700 {} + && find /secrets -type f -exec chmod 600 {} +
ENTRYPOINT ["/probe","real-secrets"]
