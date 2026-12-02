FROM debian:bookworm-slim
COPY probe /probe
COPY setup.sh /setup.sh
RUN sh /setup.sh
ENTRYPOINT ["/probe","real-secrets"]
