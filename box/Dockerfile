# The OSCAR Box: a small Debian that OSCAR imports into WSL2 as its sandbox.
# Built by box/build.ps1 for linux/amd64 and linux/arm64 from these same lines.
# Inputs are pinned: the base by digest, Debian packages by a snapshot date, Typst, DM Mono,
# python-pptx and the Node libraries by version and checksum (Node through its lock file).
FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG TARGETARCH
ARG SNAPSHOT=20261201T000000Z
ARG TYPST=v0.15.1
ARG TYPST_SHA_amd64=a6d077d0a95eed5a2eba715b2dae06be954f624ccbf85758a03f389ded33118c
ARG TYPST_SHA_arm64=5aa8d74a3d906e60ea12a66ac2f37f8eef1b14cbad7182a745e393a10c23dcee
ARG FONTS_COMMIT=986a8089ce76db1064d1baf745dcde8cde756f45
ENV DEBIAN_FRONTEND=noninteractive LANG=C.UTF-8

RUN printf 'Types: deb\nURIs: http://snapshot.debian.org/archive/debian/%s\nSuites: trixie trixie-updates\nComponents: main\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\nCheck-Valid-Until: no\n\nTypes: deb\nURIs: http://snapshot.debian.org/archive/debian-security/%s\nSuites: trixie-security\nComponents: main\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\nCheck-Valid-Until: no\n' "$SNAPSHOT" "$SNAPSHOT" > /etc/apt/sources.list.d/debian.sources \
 && apt-get -o Acquire::Retries=5 update \
 && apt-get -o Acquire::Retries=5 install -y --no-install-recommends \
      ca-certificates curl xz-utils iproute2 util-linux procps \
      python3 python3-pip python3-docx python3-openpyxl python3-matplotlib python3-pandas \
      python3-lxml python3-pil python3-xlsxwriter python3-typing-extensions \
      nodejs npm \
      libreoffice-writer-nogui libreoffice-impress-nogui libreoffice-calc-nogui \
      texlive-latex-base texlive-latex-recommended texlive-fonts-recommended lmodern \
      poppler-utils \
      fonts-inter fonts-manrope fonts-ebgaramond fonts-adobe-sourcesans3 fonts-jetbrains-mono \
      fonts-crosextra-carlito fonts-crosextra-caladea fonts-dejavu-core fonts-liberation \
 && pip install --no-deps --break-system-packages --no-cache-dir python-pptx==1.0.2 \
 && rm -rf /var/lib/apt/lists/*

# Typst, from its own release, checked.
RUN sha=$(eval echo \$TYPST_SHA_$TARGETARCH) \
 && arch=$([ "$TARGETARCH" = arm64 ] && echo aarch64 || echo x86_64) \
 && curl -fsSLo /tmp/typst.tar.xz "https://github.com/typst/typst/releases/download/$TYPST/typst-$arch-unknown-linux-musl.tar.xz" \
 && echo "$sha  /tmp/typst.tar.xz" | sha256sum -c - \
 && tar -xJf /tmp/typst.tar.xz -C /tmp && mv /tmp/typst-*/typst /usr/local/bin/typst && rm -rf /tmp/typst*

# DM Mono (SIL Open Font License), for the Dawnlight theme's technical text.
RUN mkdir -p /usr/local/share/fonts/dmmono && cd /usr/local/share/fonts/dmmono \
 && for f in DMMono-Regular.ttf:55b4c98f123daebb3ed27947ba47b2af00554fc6284d639a540bcef5e6258ad2 \
             DMMono-Medium.ttf:fd327daf461db87b44a87def475d251bf03b997f7c07d9680592d75dbbfaad0b \
             OFL.txt:2bada5ea45c3c63b7f1ea1f88ce9672c9e4f0c42b2c3b7378949084fe55a3066; do \
      n=${f%%:*}; s=${f#*:}; curl -fsSLo "$n" "https://raw.githubusercontent.com/google/fonts/$FONTS_COMMIT/ofl/dmmono/$n"; \
      echo "$s  $n" | sha256sum -c -; done \
 && fc-cache -f >/dev/null

COPY node/package.json node/package-lock.json /opt/oscar/node/
RUN cd /opt/oscar/node && npm ci --omit=dev --no-audit --no-fund && npm cache clean --force

COPY wsl.conf /etc/wsl.conf
COPY oscar-run /usr/local/bin/oscar-run
RUN chmod 755 /usr/local/bin/oscar-run \
 && useradd -m -u 1000 -s /bin/sh box \
 && mkdir -p /exchange && chown root:root /exchange && chmod 755 /exchange \
 && echo "oscar-box $TARGETARCH typst=$TYPST snapshot=$SNAPSHOT" > /etc/oscar-box \
 && rm -rf /root/.npm /root/.cache /usr/share/doc/* /usr/share/man/* /var/cache/apt/* /tmp/*
