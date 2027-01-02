# Facteur (fili-mail): build and install.
#
#   make                       build the release binary
#   make test                  unit tests (the engine alone, no Qt needed to link them)
#   sudo make install          install under /usr/local (PREFIX=/usr for a system package)
#   make install DESTDIR=pkg PREFIX=/usr      stage into a directory (packagers)
#   make install-data PREFIX=~/.local         everything but the binary (launcher, icon, licences, what the shell reads)
#
# Everything the application brings to the Filigrane desktop lives here and is installed together: the program, the launcher,
# the icon, and shell/ (the module of the fili-bar, the fallback menu of the bar, the brief of Lia), which ends in
# $(DATADIR)/filigrane/shell/ where `fili-bar link-system` finds it.
#
# cxx-qt finds Qt through qmake. QMAKE overrides the search below (Qt 6 only), for example
#   make QMAKE=/opt/qt6/bin/qmake6
PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
CARGO ?= cargo
TARGET_DIR ?= $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
QMAKE ?= $(firstword $(wildcard /usr/lib/qt6/bin/qmake6 /usr/lib64/qt6/bin/qmake6 /usr/lib/qt6/bin/qmake /usr/lib64/qt6/bin/qmake) $(shell command -v qmake6 qmake-qt6 2>/dev/null))
export QMAKE

.PHONY: all build check dev run test install install-data uninstall test-compose

all: build

build:
	$(CARGO) build --release --locked

# Formatting and clippy (pedantic + perf, from [lints] in Cargo.toml), with the window and without it as the tests build.
check:
	$(CARGO) fmt --all --check
	$(CARGO) clippy --release --locked --all-targets -- -D warnings
	$(CARGO) clippy --locked --all-targets --no-default-features --features integration-test-credentials -- -D warnings

# The engine tests link without Qt. They run in debug with the test credential store: the integration tests of tests/cli.rs
# need it (it refuses release builds), otherwise they look for a Secret Service and stop at auth_signed_out.
# The agent feature (not in the default build) is checked too, so that it cannot stop compiling unseen.
test:
	$(CARGO) check --locked --no-default-features --features agent
	$(CARGO) test --locked --no-default-features --features integration-test-credentials
	python3 -I scripts/check-kit-qml.py
	python3 -I scripts/check-pane-names.py
	python3 -I scripts/check-compose-keys.py
	python3 -I scripts/check-compose-drop.py
	python3 -I scripts/check-send-now.py
	python3 -I scripts/check-i18n.py
	python3 -I scripts/check-shell-menu.py
	python3 -I scripts/fili-api-lint --app .

install: build install-data
	install -Dm755 $(TARGET_DIR)/release/fili-mail $(DESTDIR)$(BINDIR)/fili-mail
	ln -sf fili-mail $(DESTDIR)$(BINDIR)/facteur

install-data:
	install -Dm644 data/fili-mail.desktop $(DESTDIR)$(DATADIR)/applications/fili-mail.desktop
	install -Dm644 data/icons/hicolor/scalable/apps/fili-mail.svg $(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/fili-mail.svg
	install -Dm644 LICENSE $(DESTDIR)$(DATADIR)/licenses/fili-mail/LICENSE
	install -Dm644 NOTICE $(DESTDIR)$(DATADIR)/licenses/fili-mail/NOTICE
	for f in licenses/*; do install -Dm644 $$f $(DESTDIR)$(DATADIR)/licenses/fili-mail/$$(basename $$f); done
	mkdir -p $(DESTDIR)$(DATADIR)/filigrane/shell
	cp -r shell/. $(DESTDIR)$(DATADIR)/filigrane/shell/

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/fili-mail $(DESTDIR)$(BINDIR)/facteur
	rm -f $(DESTDIR)$(DATADIR)/applications/fili-mail.desktop
	rm -f $(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/fili-mail.svg
	rm -rf $(DESTDIR)$(DATADIR)/licenses/fili-mail
	rm -rf $(DESTDIR)$(DATADIR)/filigrane/shell/fili-bar/mail
	rm -f $(DESTDIR)$(DATADIR)/filigrane/shell/ctl/fili-mail.json $(DESTDIR)$(DATADIR)/filigrane/shell/appmenu/fili-mail.json $(DESTDIR)$(DATADIR)/filigrane/shell/lia/fili-mail.md $(DESTDIR)$(DATADIR)/filigrane/shell/contacts/fili-mail.toml $(DESTDIR)$(DATADIR)/filigrane/shell/share/fili-mail.toml $(DESTDIR)$(DATADIR)/filigrane/shell/firewall/fili-mail.toml

# Development. `make dev` builds without link-time optimisation (target/fast); `make run` starts that build with the QML read from the source folders,
# so after a change of a .qml file just run it again, no build. `make run ARGS=...`.

dev:
	$(CARGO) build --profile fast

# The message card driven by a script, without a screen (tests/compose/Main.qml). Its own folders, clipboard and no
# session bus: an open window of Facteur and its drafts are neither reached nor touched.
T = $(abspath $(TARGET_DIR))/test-compose
test-compose: dev
	@rm -rf $(T) && mkdir -p $(T)/run $(T)/home $(T)/bin && chmod 700 $(T)/run
	@python3 -I tests/compose/picture.py $(T)/picture.png
	@printf '#!/bin/sh\ncase "$$1" in --list-types) echo image/png;; *) cat %s;; esac\n' '$(T)/picture.png' > $(T)/bin/wl-paste && chmod +x $(T)/bin/wl-paste
	PATH=$(T)/bin:$$PATH HOME=$(T)/home XDG_RUNTIME_DIR=$(T)/run XDG_STATE_HOME=$(T)/state XDG_CONFIG_HOME=$(T)/config \
	XDG_CACHE_HOME=$(T)/cache DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent FILI_LANG=en QT_QPA_PLATFORM=offscreen \
	QT_QUICK_BACKEND=software FILI_QML_DIR=$(CURDIR)/tests/compose timeout 90 $(TARGET_DIR)/fast/fili-mail

run:
	@test -x $(TARGET_DIR)/fast/fili-mail || { echo "build first (make dev)" >&2; exit 1; }
	FILI_QML_DIR=$(CURDIR)/qml QT_QUICK_BACKEND=software $(TARGET_DIR)/fast/fili-mail $(ARGS)
