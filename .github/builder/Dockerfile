# The image the CI builds and tests Facteur in: Void (the distribution it is developed on) with the toolchain and Qt already
# installed. The `image` job of ci.yml builds it when this file changes and once a week (Void is rolling), and keeps it on ghcr.io.
FROM ghcr.io/void-linux/void-glibc-full:latest
RUN xbps-install -Syu xbps || true
RUN xbps-install -Syu \
 && xbps-install -y bash cargo gcc make pkg-config python3 git qt6-base-devel qt6-declarative-devel qt6-svg-devel qt6-wayland openssl-devel \
 && rm -rf /var/cache/xbps/*
