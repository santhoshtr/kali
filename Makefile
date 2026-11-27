SHELL := /usr/bin/env bash
.SHELLFLAGS := -eu -o pipefail -c

FAMILY := Kali
UFODIR := sources/ufo
FONTSDIR := fonts
BIN := target/release/kali

.PHONY: all ufo build clean

all: build

$(BIN): src/main.rs Cargo.toml
	cargo build --release

ufo: $(BIN)
	$(BIN) build --config config.yaml --output $(UFODIR)

build: ufo
	@mkdir -p $(FONTSDIR)
	fontc -o $(FONTSDIR)/$(FAMILY)-variable.ttf $(FAMILY).designspace

clean:
	rm -rf $(FONTSDIR) $(UFODIR)
