# The image of a Voxarium server. It holds the program and not the models: those are downloaded once, into /data.
#   docker build --build-context package=<folder of the Linux package> [--build-arg GPU=1] -t voxarium .
FROM ubuntu:24.04
ARG GPU=
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libgomp1 libstdc++6 tini ${GPU:+libvulkan1 mesa-vulkan-drivers} \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --home-dir /data --shell /usr/sbin/nologin voxarium \
 && install -d -o voxarium -g voxarium -m 700 /data
COPY --from=package --chmod=755 voxarium /usr/local/bin/voxarium
COPY --from=package LICENSE NOTICE TERMS.md PRIVACY.md /usr/share/doc/voxarium/
COPY --from=package licenses /usr/share/doc/voxarium/licenses
ENV VOXARIUM_DIR=/data HOME=/data LANG=C.UTF-8 VOXARIUM_CONTAINER=${GPU:+gpu}
ENV VOXARIUM_CONTAINER=${VOXARIUM_CONTAINER:-cpu}
USER voxarium
VOLUME /data
EXPOSE 8766
HEALTHCHECK --interval=30s --timeout=10s --start-period=20s CMD voxarium status | grep -q '"running":true'
# tini passes the signals on and collects the engines that end.
ENTRYPOINT ["tini", "--", "voxarium"]
CMD ["server"]
