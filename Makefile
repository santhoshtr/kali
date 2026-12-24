SHELL := /usr/bin/env bash
.SHELLFLAGS := -eu -o pipefail -c

FAMILY := Kali
UFODIR := sources/ufo
FONTSDIR := fonts
BIN := target/release/kali
INSTALLDIR ?= $(HOME)/.local/share/fonts/$(FAMILY)

.PHONY: all ufo build install clean $(BIN)

all: build

$(BIN):
	cargo build --release

ufo: $(BIN)
	$(BIN) build --config config.yaml --output $(UFODIR)

build: ufo
	@mkdir -p $(FONTSDIR)
	fontc -o $(FONTSDIR)/$(FAMILY)-variable.ttf $(FAMILY).designspace

install: build
	@mkdir -p $(INSTALLDIR)
	@cp $(FONTSDIR)/*.ttf $(INSTALLDIR)
	@fc-cache -f $(INSTALLDIR)

clean:
	rm -rf $(FONTSDIR) $(UFODIR)
