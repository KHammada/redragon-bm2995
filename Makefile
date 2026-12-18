PREFIX ?= /usr/local
ID = io.github.khammada.RedragonBm2995
UDEVDIR ?= $(PREFIX)/lib/udev/rules.d
FILES = $(DESTDIR)$(PREFIX)/bin/redragon-bm2995 \
	$(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop \
	$(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml \
	$(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg \
	$(DESTDIR)$(PREFIX)/share/icons/hicolor/symbolic/apps/$(ID)-symbolic.svg \
	$(DESTDIR)$(UDEVDIR)/70-redragon-bm2995.rules

all:
	cargo build --release --locked

install: all
	install -Dm755 target/release/redragon-bm2995 $(DESTDIR)$(PREFIX)/bin/redragon-bm2995
	install -Dm644 data/$(ID).desktop $(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop
	install -Dm644 data/$(ID).metainfo.xml $(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml
	install -Dm644 data/icons/hicolor/scalable/apps/$(ID).svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	install -Dm644 data/icons/hicolor/symbolic/apps/$(ID)-symbolic.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/symbolic/apps/$(ID)-symbolic.svg
	install -Dm644 udev/70-redragon-bm2995.rules $(DESTDIR)$(UDEVDIR)/70-redragon-bm2995.rules
ifeq ($(DESTDIR),)
	-gtk-update-icon-cache -qtf $(PREFIX)/share/icons/hicolor
	-update-desktop-database -q $(PREFIX)/share/applications
	-udevadm control --reload && udevadm trigger --subsystem-match=hidraw
endif

uninstall:
	rm -f $(FILES)

.PHONY: all install uninstall
